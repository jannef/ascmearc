# Creature traits: one declared set that rules query

Design for #3651. Written against `origin/main` at 27efb1be5. Paths are under
`crates/ascmearc-core/src/` unless they start with `assets/`, `xtask/`, `docs/` or `wiki/`.

## Summary

- A **trait** is one declared yes-or-no fact about what a creature is: `airborne`, `incorporeal`,
  `undead`, `goblin`. Each is declared once in `assets/data/traits/`, with its meaning and the
  traits it implies. A word no file declares is a load error.
- A creature file lists `traits` (and `lacks`, to refuse one that would be implied). These replace
  `tags`, eleven booleans and four options on `CreatureDef`, and four rules-file lists.
- A creature's **effective traits** are a 256-bit set: its body's, its race's, and those granted
  by its statuses, worn items and talents. The set is a derived number on the actor, remade at
  the existing edit guard (`world/turn/actor_derived.rs`), never saved.
- Rules ask **one question**, `World::has_trait(id, Trait)`, for the trait that means what the
  rule needs. Reasons live in data as implications: `airborne` and `incorporeal` each imply
  `weightless`, and a floor trap asks only `weightless`.
- Owner decisions: an incorporeal creature springs no floor trap, ever. A bat is `airborne` and
  corporeal. No ghost is `airborne` unless its file says so.
- One migration PR. No new content, no new spell, no new screen.

## 1. What exists today, and what happens to it

### 1.1 Booleans and options on `CreatureDef` (`content/creature.rs:1002`)

Counts are creature files under `assets/` that set the field.

| Field | Files | Readers outside tests | Verdict |
|---|---:|---|---|
| `flies` | 13 | `World::flies` (`world/creatures/flight.rs:35`) at 17 sites, plus 4 direct reads (§4.1) | **replaced** by `airborne` |
| `swims` | 13 | `World::swims`, `opens_to` (`world/levels/swim.rs:104,119`), `player_moves` (`travel.rs:192`), `priced_step` (`world/turn/schedule.rs:359`), wiki | **replaced** by `aquatic` |
| `rooted` | 10 | `World::is_rooted` (`world/creatures/rooted.rs:23`), `World::rooted` (`world/magic/spell_type.rs:134`: a second copy of the same read), `may_follow`, `follow_along`, dump, wiki | **replaced** by `rooted`; the duplicate reader goes |
| `shadowy` | 5 | `unseen.rs:131`, `perception/actors.rs:54`, dump, wiki | **replaced** by `shadowy` |
| `lurks` | 5 | `world/combat/lurk.rs:18`, `stair_followers.rs:71`, dump, wiki | **replaced** by `lurker` |
| `hunts` | 1 | `world/creatures/unseen.rs:286`, wiki | **replaced** by `scent-hunter` |
| `opens_doors` | 167 | `world/creatures/ai.rs:555,663`, `content/animated.rs:498`, wiki | **replaced** by `opens-doors` |
| `incorporeal = { wall_defence }` | 27 | `Content::incorporeal` (`world/creatures/incorporeal.rs:49`) at 8 sites, `has_vitals`, wiki | **split**: the trait `incorporeal`, and a plain number field `wall_defence` (load error without the trait) |
| `vitals = false` | 2 | `Content::has_vitals` (`content/surprise.rs:197`) | **replaced** by `no-vitals` |
| `mind = true/false` | 45 / 1 | `Content::has_mind` (`content/mind_and_eyes.rs:52`) | **replaced**: `lacks = ["mindless"]` / `mindless` |
| `eyes` | 0 | `Content::has_eyes` | **removed** (no file sets it); `eyeless` is the trait |
| `invisible = true` | 1 | `Actor::invisible` (`world/creatures/unseen.rs:80`) | **replaced** by `invisible`; the fading form's `cooldown` stays a field (`fades`) |
| `tameable` | 18 | `world/allies/tame.rs:82`, `beside.rs:297`, wiki | **replaced** by `tameable` |
| `corpse = false` | 137 | `corpse_of`, `content/drops.rs:175`, loaders | **replaced** by `no-corpse` |
| `everlasting` | 11 | `fight.rs:1486`, `crystal.rs:191`, loaders | **replaced** by `everlasting` (the loader's check stays: a unique's alone, never with `no-corpse`) |
| `unique`, `stray`, `dread`, `grades`, `rarity` | | populations, spawns, `Progress::uniques` | **stay fields**: they say how a population draws or makes a type, are asked before any actor exists, and nothing can grant them |
| `budge` (three values), `training`, `blood` (a colour or none), `invisible`'s cooldown | | | **stay fields**: not yes-or-no |

The line drawn: a trait is a yes-or-no fact about what the creature *is*, which a rule asks of an
actor in play. A field holds a number, an id, a block, or roster bookkeeping. After the
migration a new `bool` on `CreatureDef` needs a reason a reviewer accepts.

### 1.2 String tags (`content/tag.rs`)

`tags: Vec<String>` is a flat pool nothing declares: 55 distinct words in the creature files
(more in the animated types' and the campaigns'), compared by spelling.

**Rules that spell a tag in code.** All become a `Trait` variant (§3).

| Tag | Reader |
|---|---|
| `undead` | `World::is_undead` (`world/health/heal_harm.rs:46`), `shrive.rs:38`, `grade.rs:44`, `xtask/src/wiki/ending.rs:59` |
| `sapient` | `Actor` (`world/turn/actor.rs:325`), `world/health/form.rs:113`, `world/character/polymorph.rs:123` |
| `breathing` | `SeenActor::has_tag` (`perception/seen.rs:170`), breath particles |
| `fiend` | `world/combat/shrive.rs:15` |
| `undead`, `construct`, `elemental` | `LIFELESS` (`world/magic/spell_rule.rs:39`), with an `animated.is_none()` clause beside it |
| `mimic` | `world/creatures/mimic.rs:50` |
| `tower_wizard` | `xtask/src/wiki/dungeons.rs:409` |

**Rules files that list tags to mean one thing.** Each list is an implication written in the wrong
place. All four are **removed**; the implication moves to the implying trait's file.

| File and key | Today | Becomes |
|---|---|---|
| `assets/data/rules/mind_and_eyes.toml` `mindless` | `undead`, `construct`, `vermin` (and animated, in code) | each `implies = ["mindless"]`; the file and `content/mind_and_eyes.rs` are deleted |
| the same file's `eyeless` | `eyeless` | the trait itself |
| `assets/data/surprise.toml` `no_vitals` | `elemental`, `skeleton`, `spirit`, `construct` (and incorporeal and animated, in code) | each `implies = ["no-vitals"]` |
| `assets/data/rules/webs.toml` `at_home` | `spider` | `spider` `implies = ["web-proof"]` |
| `assets/data/rules/smite.toml` `unholy` | `undead`, `fiend`, `demon`, `devil`, `yugoloth` | each `implies = ["unholy"]` |

**Data that maps a tag to a value.** These **stay as they are**, keyed by trait id and checked
against the registry at load (several already refuse a tag no type carries):
kill quests (`content/quest.rs:359`, `quest_roll.rs:323`), vault monster pools
(`content/monster_pool.rs:110`), drops (`content/drops.rs:175`), corpse gifts
(`content/hunger.rs` `by_tag`), piety for kills (`content/piety.rs:343`), offerings
(`content/offering.rs:160`), laws (`world/character/laws.rs:120`), oaths and sworn foes
(`world/character/oath.rs:38`, `content/foes.rs`), banes and favoured foes
(`world/combat/bane.rs:30`, `ambush.rs:255`), crystal colours and rare crystals
(`content/crystal.rs:174`, `world/crafting/crystal.rs:200`), gear condition
(`gear/condition.rs:53`), spell `only` and `immune_tags` (`world/magic/spell_rule.rs:65`,
`content/spell_type.rs:188`), summoning bias (`world/creatures/summon.rs:109`,
`content/summon.rs:108`), parley (`world/creatures/parley.rs:79`), beast friends
(`world/allies/beast_friend.rs:38`), kin (`content/species.rs:138`, `talent.rs` `kin_to`),
templates' `needs` (`world/character/template.rs:17`), grade words (`content/creature.rs:866`),
the sound map and creature particles (`content/sound/map.rs:545`,
`content/particles/load.rs:163`). They ask about a type (often a dead actor's), so they read
`Content::kind_has`.

### 1.3 What grants a nature at run time today

No status, spell or item grants flying or levitation: no file under `assets/data/status/` or
`assets/data/spells/` mentions either. What exists is one bespoke flag per source:

| Source | Flag | Reader | Verdict |
|---|---|---|---|
| status Invisible (`assets/data/status/170-invisible.toml`) | `unseen` | `Effects::unseen` (`status.rs:355`) | **replaced** by `grants = ["invisible"]` |
| unique Deep Night (`assets/data/uniques/deep_night.toml`) | `invisible` | `Actor::invisible` | **replaced** by `grants = ["invisible"]` |
| status Seeing (`620-seeing.toml`) | `sees_unseen` | `Effects::sees_unseen` | **replaced** by `grants = ["sees-invisible"]` |
| status Water-borne (`380-water_borne.toml`) | `ice_holds` | `Actor::ice_holds` (`world/turn/actor.rs:1509`) | **replaced** by `grants = ["water-walker"]` |
| the same status; talent Undertow | `wades_free`; effect `wades_free` | `Actor::wades_free` (`actor.rs:1502`) | **replaced** by `grants = ["wades-free"]` on both |
| unique powers Firewalk, Barefoot, Trapwise (`content/unique.rs`) | blocks with numbers, terrains, messages | `walks_fire`, `treads_safely` | **stay**: not yes-or-no |
| status fields `flees`, `sleeps`, `hides`, `statue`, `flat_footed`, `quenched`, ... | | | **stay**: what the status does to a turn, not what its bearer is. One moves later only when a rule must ask a creature kind the same question |

### 1.4 Polymorph, races, the player

- **Polymorph** (`docs/design/polymorph.md`, built: status `form`, `world/character/polymorph.rs`)
  changes `Actor::creature`, the body (`actor_derived.rs` `Inputs::creature`). The trait system
  **extends** it with no new code path: the body's traits are part of the set, and the guard
  remakes the set when the body changes. A sheep is not `sapient`; a druid shaped as a bat is
  `airborne`.
- **Races**: `RaceDef::tags` (`content/race.rs:348`), read only by `body_has_tag`
  (`world/character/template.rs:17`). **Replaced** by `RaceDef::traits`, part of the set.
- **The player** is the creature `player` (`tags = ["breathing", "sapient"]`), plus its race.
  Nothing special: the same set, the same query. `World::is_rooted`'s "never the player" clause
  goes, since the player's set has no `rooted`.

### 1.5 Items, objects, terrain

- `ObjectDef` has 6 booleans and no tags; `ObjectDef::flies` (`content/object.rs:699`) is about
  missiles. Not the same idea; **untouched**.
- Terrain's undeclared kind is #3634 (one declared form per terrain). **Untouched**: a terrain
  has one form, a creature has many traits.
- Banes and crystal colours on items point at creature traits (§1.2); they follow the rename.

## 2. The system

### 2.1 The registry: `assets/data/traits/`

One file per trait, named by its id, as creatures are (a roster PR that adds a kind adds a file
and edits no shared one). Notes in `assets/data/traits/README.toml`.

```toml
# assets/data/traits/incorporeal.toml
[[trait]]
id = "incorporeal"
means = "It has no solid body: it passes through walls and shut doors and may stand inside them."
implies = ["weightless", "web-proof", "no-vitals"]
```

| Key | Meaning |
|---|---|
| `id` | the word data and action text use; `content/tag.rs::check`'s form (no `:` or whitespace) |
| `means` | one sentence, the wiki's words (as `crystals.toml` holds the wiki's words); never shown in the game |
| `implies` | traits every bearer also has; optional |

Load checks (`content/traits.rs`, new), each an error naming the file:

- an id declared twice; an `implies` naming no trait; an implication cycle;
- more than 256 traits;
- a `Trait` variant (§2.3) no file declares, once the folder is loaded;
- a word in any creature's, race's, status's, unique's or talent's trait list, or in any data
  list of §1.2, that no file declares;
- a trait nothing bears, grants or is implied into (a stale file), unless it is a `Trait` variant.

Content without the folder (a test fixture) loads as `content/required.rs` lets a missing table
load: the `Trait` variants exist with no implications, and a creature's words declare
themselves. The built-in content, and anything overlaid on it, always has the folder.

Implications are closed once at load: each trait's closure, each creature type's set, and each
granting source's set are stored as finished sets. Nothing walks implications during play.

### 2.2 Creatures

```toml
traits = ["undead", "spirit", "incorporeal"]   # was tags, plus the booleans
lacks = ["mindless"]                           # was mind = true
wall_defence = 4                               # was incorporeal = { wall_defence = 4 }
```

A type's set is the closure of `traits`, never passing through a trait in `lacks`. `lacks` must
name a trait the type would otherwise have by implication (else a load error: a stale or
pointless line). It is the one exception mechanism, and replaces `mind = true`.

### 2.3 Effective traits and the query

```rust
pub struct TraitId(u8);                 // a place in the set
pub struct TraitSet([u64; 4]);          // Copy, 32 bytes
pub enum Trait { Airborne, Incorporeal, Weightless, /* §3 */ }   // the traits rules name

impl Actor   { pub fn is(&self, t: Trait) -> bool }               // one bit of its derived set
impl World   { pub fn has_trait(&self, id: ActorId, t: Trait) -> bool }  // gone actor: false
impl Content { pub fn kind_has(&self, c: CreatureId, t: TraitId) -> bool }
```

- **`Trait`** is the list of traits the rules name in code: a variant per row of §3, so a rule
  cannot misspell one. Its discriminant is its bit. Data-only traits (`goblin`, `archer`) take
  the bits after, in file path order. Bit places are never saved or hashed.
- **`World::has_trait`** is the one question for a rule about an actor in play; `Actor::is` is
  the same read where the rule already holds the actor. `World::flies`, `swims`, `is_rooted`,
  `rooted`, `is_undead`, `Actor::invisible`, `ice_holds`, `wades_free`, `Content::has_mind`,
  `has_eyes`, `has_vitals`, `incorporeal`, `has_tag` and `body_has_tag` are deleted.
- **`Content::kind_has`** is for a question with no actor: a quest counting a kill, the wiki, a
  loader, the generator's pools. It reads the type's stored set.
- **The effective set** = the body type's set ∪ the race's (the player) ∪ the `grants` of every
  status on it, every unique it wears, and every talent it holds. It is a fourth derived number
  in `Derived` (`world/turn/actor_derived.rs:125`). Its inputs (`creature`, `effects`,
  `inventory`, talents) are already locked inputs that `Actor::edit` remakes the numbers from,
  `World::assemble` already makes them on load, and `World::check_derived` already asserts them
  fresh in debug builds. No new chokepoint.
- **Determinism**: a set is four words; union and bit test have no order. The wiki and dumps
  list a set in bit order. No `HashMap` anywhere.

### 2.4 Granted traits: lifetime and saves

`grants = ["..."]` is one new optional key on a status, a unique item, and a talent effect
(`{ kind = "trait", id = "..." }`). A spell grants a trait by laying a status, as spells already
lay statuses.

| Granted by | Lasts | Saved as |
|---|---|---|
| a status | while the status is on the actor | the status (already saved) |
| a worn unique | while it is worn | the equipment (already saved) |
| a talent, boon or template | while it is held | the talents (already saved) |
| a form (polymorph) | while the form holds; the body's set, not a grant | `Actor::creature` and `underneath` (already saved) |

Nothing about traits is saved or hashed. A granted trait cannot outlive or lose its source,
because it is recomputed from the sources.

Not built: a source that *removes* a trait (a grounded bat). Nothing needs it today. When
something does, it is one mask applied at the same place.

### 2.5 Cost (reasoned, not measured)

| Read | Today | After |
|---|---|---|
| `flies`, `swims`, `rooted` | actor lookup, then the creature table, then a field of a large `CreatureDef` | actor lookup, then one word of the actor: one memory touch fewer |
| `ice_holds`, `wades_free`, `invisible` | actor lookup, then a walk of its effects with a status-table read each, then its worn uniques | the same one word |
| `has_mind`, `has_vitals`, `catchable` | a string compare per tag per listed tag | one bit |

The cost moves to the edit guard: a union of a few stored sets when a status, item, talent or
body changes. `Derived` grows by 32 bytes (computed: the actor from 424 to 456 bytes,
`docs/dev/creatures.md` "Derived numbers"). The migration PR runs `cargo xtask bench-turns` on
`main` and the branch as its gate: no row may move beyond the runs' spread. If it does, the
fallback is a 128-bit set (16 bytes; about 85 traits exist after the migration).

### 2.6 What the player perceives

Traits are never listed in the game: hidden facts stay hidden, and the wiki states them. The
snapshot carries only what its readers need, cut to what the player perceives:

- `SeenActor` (`perception/seen.rs`) gets `traits: TraitSet`, built in `perception/actors.rs`:
  the set of the type it is **shown as** (`SeenActor::creature`, already in the snapshot), plus
  the grants of the statuses the snapshot already shows on it (`View::effects_of`) and of the
  uniques it visibly wears. A grant from a source the player does not perceive is not in it.
  The player's own entry holds their full set.
- `SeenActor::has_tag` becomes `SeenActor::is(TraitId)`. Its two readers (the sound map,
  `content/sound/map.rs:706`; breath particles, `crates/ascmearc/src/ui/creature_particles.rs:124`)
  follow. The `breathless` field goes: a mirror's image is the same actor with `breathing`
  cleared from its set.
- `perception/actors.rs:54` (the cold draught of a shadowy thing near) reads the trait from the
  concealed actor, as it reads the boolean today.
- No new screen, line or look-screen clause.

### 2.7 The wiki

`xtask/src/wiki/creatures.rs::creature_tags` (the tag table on `wiki/src/quests.md`) is replaced
by two generated tables on a new page `wiki/src/creature-traits.md`, each row anchored
`trait-<id>`:

| Table | Columns |
|---|---|
| `creature_traits` | Trait, What it means (`means`), Also makes it (the implied traits), Creatures |
| `granted_traits` | Trait, Given by (statuses, items, talents, by name) |

The page's short prose says what a trait is and that a creature can gain one for a while. The
existing derived tables read `Content::kind_has` instead of the fields (`swimming.rs:27`,
`weather.rs:34`, `surprise.rs:281`, `creatures.rs:156,427,587,1201,1570`, `companions.rs:146`,
`familiars.rs:44`, `terrain.rs:149`, `animated.rs:212`). `wiki/TERMS.md` maps the rule traits to
their rows. The trap, ice and web pages change where §4.3 changes a ghost.

## 3. The traits the rules name (`Trait`)

"Implied by" is data in the implying trait's file; it is listed here to show today's rules
carried over exactly.

| Trait | Means (for the rule that asks) | Implied by | Replaces |
|---|---|---|---|
| `airborne` | it keeps above the ground and the water | | `flies` |
| `incorporeal` | no solid body: passes through solid terrain | | `incorporeal` |
| `weightless` | it presses on nothing under it | `airborne`, `incorporeal` | the ad hoc pairs in `zone_trips`, `tread_snow` |
| `web-proof` | no web catches it | `airborne`, `incorporeal`, `spider` | three clauses of `catchable`; `at_home` |
| `aquatic` | deep water is open to it | | `swims` |
| `water-walker` | water and ice bear it | (granted) | status `ice_holds` |
| `wades-free` | wading costs it a plain step | (granted) | status and talent `wades_free` |
| `rooted` | it never leaves its cell | | `rooted` |
| `opens-doors` | it opens shut doors in its way | | `opens_doors` |
| `shadowy` | unseen on a dim cell unless adjacent | | `shadowy` |
| `invisible` | eyes miss it | (also granted) | `invisible = true`, status `unseen`, unique `invisible` |
| `sees-invisible` | its eyes do not miss the invisible | (granted) | status `sees_unseen` |
| `eyeless` | no eyes: no gaze, no flash, not fooled by invisibility | | `has_eyes` |
| `mindless` | no mind to fear, fool or charm | `undead`, `construct`, `vermin`, `animated` | `has_mind`, `mind_and_eyes.toml` |
| `no-vitals` | no vitals for a sneak or critical to find | `incorporeal`, `elemental`, `skeleton`, `spirit`, `construct`, `animated` | `has_vitals`, `no_vitals` |
| `lifeless` | no heartbeat; nothing to leech | `undead`, `construct`, `elemental`, `animated` | `LIFELESS` |
| `undead` | healing harms it | | the spelled tag |
| `unholy` | a smite's foe | `undead`, `fiend`, `demon`, `devil`, `yugoloth` | `smite.toml` `unholy` |
| `fiend` | shriven as the undead are | | the spelled tag |
| `sapient` | a thinking, speaking body with hands | | the spelled tag |
| `breathing` | it draws breath | | the spelled tag |
| `mimic` | it slips into a disguise | | the spelled tag |
| `lurker` | it waits for a foe to come beside it | | `lurks` |
| `scent-hunter` | it tracks the player with no one in sight | | `hunts` |
| `tameable` | it may be tamed and kept | | `tameable` |
| `no-corpse` | its death leaves no corpse | | `corpse = false` |
| `everlasting` | its corpse never rots and is always laid | | `everlasting` |

27 variants. Every other trait (`goblin`, `archer`, `spider`, ...) is data only.

## 4. The migration: one PR

### 4.1 Ground rules, site by site

Function names are the enclosing function at 27efb1be5. "Ghost" marks where an incorporeal,
non-airborne creature behaves differently after the PR.

| Site | Asks today | Asks after | Ghost |
|---|---|---|---|
| `fixtures/trap.rs:81` `step_onto_trap` | `flies` | `weightless` | **springs no floor trap** (owner) |
| `combat/weapon_active.rs:433` `stops_at`, the trap and ice stop | `flies` | `weightless` | **a drive carries it over a trap or ice** |
| the same, deep water under a drive | `flies` | `airborne` | same |
| `levels/ice.rs:451` `tread` | `flies` | `weightless` | **ice never gives under it** |
| `levels/ice.rs:467` `tread`, `:686` `shock`, `levels/swim.rs:200` | `ice_holds` | `water-walker` | same |
| `levels/ice.rs:537` `after_tread` (water quenches) | `!flies` | `!airborne` | same |
| `levels/ice.rs:694` `shock` (dropped into the water) | `!flies` | `!airborne` | same |
| `magic/zone.rs:490` `zone_trips` | `incorporeal \|\| flies` | `weightless` | same (already spared) |
| `levels/snow.rs:78` `tread_snow` | `flies \|\| incorporeal` | `weightless` | same (already spared) |
| `levels/web.rs:162-165` `catchable` | not incorporeal, not `flies`, no `at_home` tag | `!web-proof` | same (already spared) |
| `magic/zone.rs:429` `zone_burns`, `:470` `zone_fouls` (rime) | `flies` | `airborne` | same |
| `levels/fire.rs:422` `fire_burns`, `:471` `fireproof` | `flies` | `airborne` | same |
| `turn/schedule.rs:343` `priced_step` (plain price, no snow, no wading) | `flies` | `airborne` | same |
| `turn/schedule.rs:358-359` (wading is free) | `wades_free`, `swims` | `wades-free`, `aquatic` | same |
| `noise.rs:479` `plain_noise` | `flies` | `airborne` | same |
| `levels/swim.rs:119` `opens_to` | `swims \|\| flies \|\| afloat_in` | `aquatic \|\| airborne \|\| afloat_in` | same |
| `magic/spell_arc.rs:118,130` `spell_type_spreads`, `:157` `conduct` | `!flies` | `!airborne` | same |
| `levels/travel.rs:192` `player_moves` | `swims` | `aquatic` | same |

Why a ghost changes only where weight is the reason: the owner's decision covers traps, and ice
and a drive's trap stop are the same reason (nothing presses). Fire, rime, wading, the water's
current and being quenched are about a thing being *in* the fire or the water, and a ghost is. A
ghost that should drift over water lists `airborne` in its file; that is a roster choice per
type, not part of this PR.

Left as they are, as `flight.rs` says today: door and chest traps (sprung by hand), an unstable
room's warp (the room's, not a trap's), clouds, a spell's or a breath's fire, the brink terrains.

### 4.2 Every other rule site

| Site | Asks today | Asks after |
|---|---|---|
| `creatures/rooted.rs:23` `is_rooted`; `magic/spell_type.rs:123` `spell_type_shove`, `:134`; `magic/spell_rule.rs:200` `driven`; `levels/stair_followers.rs:69` `may_follow`; `allies/ally.rs:624` `follow_along` | `rooted` | `rooted` |
| `creatures/ai.rs:555` `route`, `:663` `creature_steps` | `opens_doors` | `opens-doors` |
| `creatures/ai.rs:557,661`; `creatures/incorporeal.rs:70` `wall_defence`; `levels/travel.rs:146`; `combat/shoot.rs`; the spawn check | `Content::incorporeal` | `incorporeal` (and the `wall_defence` field) |
| `creatures/unseen.rs:80` `Actor::invisible`, `invisible_to` | innate, status, unique | `invisible`; `sees-invisible`; `eyeless` |
| `creatures/unseen.rs:131` `eyes_miss`; `perception/actors.rs:54` | `shadowy` | `shadowy` |
| `creatures/unseen.rs:286` `hunted` | `hunts` | `scent-hunter` |
| `combat/lurk.rs:18` `lurker_waits`; `levels/stair_followers.rs:71` | `lurks` | `lurker` |
| `health/fear.rs` `fearless`; `combat/ambush.rs` `has_mind`; `skills/feint.rs` `feint_rider`; `allies/charm.rs` `uncharmable` | `Content::has_mind` | `!mindless` |
| `creatures/gaze.rs` `has_eyes`; `magic/spell_rule.rs` `sees_flash` | `Content::has_eyes` | `!eyeless` |
| `content/surprise.rs:197` `has_vitals`, `vitals_less` | four sources | `no-vitals` |
| `magic/spell_rule.rs:364` `living` | `LIFELESS`, `animated` | `!lifeless` |
| `health/heal_harm.rs:46` `is_undead`, `heal_hurts`; `grade.rs:44` | tag `undead` | `undead` |
| `combat/shrive.rs:38` `shriven` | `undead` or tag `fiend` | `undead` or `fiend` |
| `content/smite.rs:58` `unholy` | the `unholy` list | `unholy` |
| `turn/actor.rs:325`; `health/form.rs:113` `body_refuses`; `character/polymorph.rs:123` `shed_unfitting` | tag `sapient` | `sapient` |
| `creatures/mimic.rs:50` `slips` | tag `mimic` | `mimic` |
| `allies/tame.rs:82` `start_tame`; `beside.rs:297` `fits` | `tameable` | `tameable` |
| `combat/fight.rs:1486` `dies`; `crafting/crystal.rs:191` `crystallise`; `Content::corpse_of`; `content/drops.rs:175`; `content/layer_boss.rs:20`; `content/load_items.rs:311` | `corpse`, `everlasting` | `no-corpse`, `everlasting` |
| `character/template.rs:17` `body_has_tag` | type and race tags | the effective set |
| the data-keyed readers of §1.2 | `has_tag`, `tags.contains` | `kind_has` |
| `dump/actors.rs:188-296`, `dump/json.rs` | the fields | the traits |

### 4.3 Behaviour that changes

Only an incorporeal creature's, in three places, each with a test written first and seen to fail:

1. it springs no floor trap (`step_onto_trap`);
2. ice never gives way under its step (`tread`);
3. a knockback, shove or push carries it over a trap or ice (`stops_at`).

Everything else is the same answer from a different read. The migration proves that with one
test over all built-in content, written before the fields are deleted: for every creature type,
the old readers and the new set agree (`flies` ⇔ `airborne`, `has_mind` ⇔ not `mindless`,
`has_vitals` ⇔ not `no-vitals`, every tag ⇔ its trait, ...). The test is deleted with the old
readers in the same PR.

### 4.4 Data

- New: `assets/data/traits/` (about 85 small files and a README).
- Every creature file (311), the animated table (`assets/data/animated.toml`) and the campaigns'
  creatures: `tags` and the fields of §1.1 become `traits`, `lacks`, `wall_defence`. A script
  does it; its output is checked by §4.3's agreement test.
- `assets/data/races.toml`: `tags` becomes `traits`. Three statuses, one unique and one talent
  take `grants` (§1.3).
- Deleted: `assets/data/rules/mind_and_eyes.toml`; the keys `no_vitals`, `at_home`, `unholy`.
- The word "tag" goes: a kill quest's `target = "tag:goblin"`, the lexicon keys `tag:<id>` in
  `assets/lang/` (both languages) and the action text `quest_roll:ID:tag:goblin` become
  `trait:`. A mechanical rename; no player-visible text changes.

### 4.5 Code deleted

`content/tag.rs`, `content/mind_and_eyes.rs`, `world/creatures/flight.rs` (its site list becomes
`docs/dev/creatures.md`'s), the fields of §1.1 marked replaced, `Incorporeal`, `Invisible::Innate`,
the status fields `unseen`, `sees_unseen`, `ice_holds`, `wades_free`, the unique's `invisible`,
the talent effect `WadesFree`, `SeenActor::breathless`, and the readers §2.3 lists.

### 4.6 MAPGEN, saves, replays

- **MAPGEN**: no bump. The generators read creature types through pools
  (`content/monster_pool.rs`, `mapgen/population.rs:114`), whose members and order are the same,
  and bit places are in no draw. The mapgen snapshots and `cargo xtask gen-vast --check` must
  pass unchanged; a moved level is a bug in the migration.
- **Saves**: nothing new is saved. A saved kill quest's `KillTarget::Tag` is renamed, with no
  shim (saves are pinned to the version).
- **Replays and the state hash**: `Derived` is never hashed. A replay through a ghost on a trap
  or on ice diverges by §4.3, as intended.

### 4.7 Docs in the same PR

`assets/data/creatures/README.toml` (the tag list becomes a pointer to `traits/`),
`docs/dev/creatures.md` ("Flying", "Rooted", "Incorporeal", "Minds and eyes", "Derived numbers",
and a new "Traits" with the site list), `docs/dev/quests.md` "Creature tags",
`docs/dev/surprise.md`, `docs/dev/audio.md`, `docs/dev/content.md`, `docs/dev/cli.md` (the action
text), `spec/` where it says what a ghost or a flyer does, and the wiki (§2.7).

## 5. What this adds, counted

| Added | Count |
|---|---|
| Data folder | 1 (`assets/data/traits/`) |
| Creature keys | 3 in (`traits`, `lacks`, `wall_defence`); 16 out |
| Keys elsewhere | `grants` on status, unique, talent effect; 6 bespoke flags out |
| Types | `TraitId`, `TraitSet`, `Trait` |
| Functions rules call | `World::has_trait`, `Actor::is`, `Content::kind_has`; about 14 readers out |
| Derived state | one field in `Derived`, at the existing guard |
| Wiki | one page, two generated tables; one table out |
| Saved state, settings, screens, content | none |

## 6. Decisions taken, and what was refused

| Decision | Refused alternative, and why |
|---|---|
| `incorporeal` implies `weightless`, not `airborne` | Implying `airborne` would let every ghost cross lakes and ignore ground fire: a wide gameplay change the owner did not ask for, and it would make incorporeality decide ground contact, which the owner rejected. `airborne` stays a per-type line |
| Rules name a `Trait` variant; data names an id | Ids resolved by name at each rule (`content/required.rs` style, 27 `Option`s) can be `None` in a fixture and make every rule handle it; a string at the rule site is the typo this issue removes |
| `lacks` for exceptions | Listing `mindless` on every mindless type by hand loses "every vermin is mindless" for the next roster PR; a per-trait `mind = true` field is today's shape |
| Implications on the implying trait's file | A list on the implied trait (`mindless = [...]`) is the shared file every roster PR would edit |
| One set for kinds and natures | Two systems (types and keywords) need two queries and a rule for which word goes where; one registry gives one typo check and one wiki table |
| A 256-bit set in `Derived` | A sorted `Vec` allocates per actor and compares in a loop; `docs/dev/optimizations.md` says to store derived state at its chokepoints, not in a lazy cache (#3402 against #3376) |
| `unique`, `stray`, `dread`, `grades` stay fields | They are draws' bookkeeping (§1.1). Moving one later is a registry file and a reader |
| No trait-removing source, no levitation content | Nothing needs them today; both fit the same guard when something does |

## 7. Not verified

- The enclosing function names in §4 were taken by a script (nearest `fn` above the line) and
  spot-checked against `docs/dev/creatures.md`, not each read.
- The tag count (55) is of one-line `tags = [...]` in creature files; multi-line lists, the
  animated table's and code-spelled ones such as `mimic` add to it. "About 85 traits" follows
  from it and is an estimate.
- Test files and fixtures that set the old fields were not counted; the fixture rule of §2.1 is
  meant to keep most of them unchanged, which the migration will show.
- No benchmark was run. §2.5 is reasoning; the gate there is the measurement.
- Whether any hand-made level or scenario places an incorporeal creature on a trap or on ice in
  a tracked snapshot or replay was not checked; such a snapshot changes by §4.3.
