# Creature traits: one declared set that rules query

Design for #3651. Written against `origin/main` at 27efb1be5. Paths are under
`crates/ascmearc-core/src/` unless they start with `assets/`, `xtask/`, `docs/` or `wiki/`.

## Summary

- A **trait** is one declared yes-or-no fact about what a creature is: `airborne`, `incorporeal`,
  `undead`, `goblin`. Each is declared once in `assets/data/traits/`, with the traits it
  implies. A word no file declares is a load error, in fixtures too.
- A creature file lists `traits` (and `lacks`, to refuse one that would be implied). These replace
  `tags`, eleven booleans and four options on `CreatureDef`, and four rules-file lists.
- A creature's **effective traits** are a 256-bit set: its body's, then those granted by its
  statuses and worn uniques, then by its talents. The set is a derived number on the actor,
  remade at the existing edit guard (`world/turn/actor_derived.rs`), never saved.
- Rules ask **one question**, `World::has_trait(id, trait)`, for the trait that means what the
  rule needs. Reasons live in data as implications: `airborne` and `incorporeal` each imply
  `weightless`, and a floor trap asks only `weightless`.
- Owner decisions: an incorporeal creature springs no floor trap, ever. A bat is `airborne` and
  corporeal. No ghost is `airborne` unless its file says so.
- **The issue's premise is partly out of date**: a ghost's own step already springs no trap and
  breaks no ice (`world/creatures/ai.rs:701,717`). It is decided there by the wall-walking read,
  a proxy, and not on the other paths onto a cell (§4.3).
- One migration PR. No new content, no new spell, no new screen.

## 1. What exists today, and what happens to it

### 1.1 Booleans and options on `CreatureDef` (`content/creature.rs:1002`)

Counts are creature files under `assets/` that set the field (311 shared files, 375 with the
campaigns').

| Field | Files | Readers outside tests | Verdict |
|---|---:|---|---|
| `flies` | 13 | `World::flies` (`world/creatures/flight.rs:35`) at 14 sites, plus 4 direct reads (§4.1) | **replaced** by `airborne` |
| `swims` | 13 | `World::swims`, `opens_to` (`world/levels/swim.rs:104,119`), `player_moves` (`travel.rs:192`), `priced_step` (`world/turn/schedule.rs:359`), wiki | **replaced** by `aquatic` |
| `rooted` | 10 | `World::is_rooted` (`world/creatures/rooted.rs:22`) and `World::rooted` (`world/magic/spell_type.rs:134`, which calls it), `may_follow`, `follow_along`, dump, wiki | **replaced** by `rooted`; both wrappers go |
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

`tags: Vec<String>` is a flat pool nothing declares: 46 distinct words over the creature,
animated, mimic and race files (`assets/lang/fi/lexicon/tag.toml` has an entry for each),
compared by spelling. The pool is already mixed: species (`goblin`), types (`undead`), roles
(`archer`), elements (`fire`), station (`outlaw`) and plain qualities (`breathing`, `sapient`,
`eyeless`).

**Rules that spell a tag in code.** Each becomes a `Trait` variant (§3).

| Tag | Reader |
|---|---|
| `undead` | `World::is_undead` (`world/health/heal_harm.rs:46`), `shrive.rs:38`, `grade.rs:44`, `xtask/src/wiki/ending.rs:59` |
| `sapient` | `Actor::slotted` (`world/turn/actor.rs:325`), `world/health/form.rs:113`, `world/character/polymorph.rs:123` |
| `breathing` | `SeenActor::has_tag` (`perception/seen.rs:170`), breath particles |
| `fiend` | `world/combat/shrive.rs:15` |
| `undead`, `construct`, `elemental` | `LIFELESS` (`world/magic/spell_rule.rs:39`), with an `animated.is_none()` clause beside it |
| `mimic` | `world/creatures/mimic.rs:50` |

xtask also spells tags: `tower_wizard` (`xtask/src/wiki/dungeons.rs:409`) and the family table
(`xtask/src/wiki/creatures.rs:327-371`, about 20 words). These stay data-only traits; xtask names
them by id through `Content::trait_id`, which is an error when the id is missing (§2.3).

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
against the registry at load. What each one sees is decided here, not left to the reader:

| It asks about | Sees | Readers |
|---|---|---|
| a **living actor** in front of the rule | the **effective set** (`has_trait`): a granted trait counts | spell `only` (`world/magic/spell_rule.rs:65`), banes and favoured foes (`world/combat/bane.rs:30`, `ambush.rs:255`), parley (`world/creatures/parley.rs:79`), beast friends (`world/allies/beast_friend.rs:38`), templates' `needs` (`may_bear`, `world/character/template.rs:27`) |
| a **type**: a kill counted, a corpse, a roster, a load-time table | the **type's set** (`kind_has`) | kill quests (`content/quest.rs:359`, `quest_roll.rs:323`), piety for kills (`world/faith/piety.rs:89`), oaths (`world/character/oath.rs:38`), laws (`world/character/laws.rs:120`), offerings (`content/offering.rs:160`), drops (`content/drops.rs:175`), corpse gifts (`content/hunger.rs` `by_tag`), crystal colours and rare crystals (`content/crystal.rs:174`, `world/crafting/crystal.rs:200`), gear condition (`gear/condition.rs:53`), vault monster pools (`content/monster_pool.rs:110`), summoning bias (`world/creatures/summon.rs:109`, `content/summon.rs:108`), `immune_tags` (`content/spell_type.rs:188`), kin (`content/species.rs:138`, `talent.rs` `kin_to`), grade words (`content/creature.rs:866`) |
| a **seen actor** in the snapshot | the set of the type it is shown as (§2.6) | the sound map (`content/sound/map.rs:545,706`), creature particles (`content/particles/load.rs:163`) |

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
| talent effect `Swimmer` (`talent/movement.rs:23`) | `movement.swimmer`, read at the same rule (`world/turn/schedule.rs:357`) | | **split**: its free wading is a grant of `wades-free`; its "never a disease from wading" stays the effect |
| talent effects `plunge_proof`, `light_on_ice`, `wading_proof` | | one rule each | **stay**: each is one rule's own exemption, asked nowhere else |
| unique powers Firewalk, Barefoot, Trapwise (`content/unique.rs`) | blocks with numbers, terrains, messages | `walks_fire`, `treads_safely` | **stay**: not yes-or-no |
| status fields `flees`, `sleeps`, `hides`, `statue`, `flat_footed`, `quenched`, ... | | | **stay**: what the status does to a turn, not what its bearer is. One moves later only when a rule must ask a creature kind the same question |

`magic/describe.rs:349,388,390` describes a potion from `sees_unseen`, `unseen`, `wades_free` and
`ice_holds` on its status; it reads the status's `grants` instead.

### 1.4 Polymorph, races, the player

- **Polymorph** (`docs/design/polymorph.md`, built: status `form`, `world/character/polymorph.rs`)
  changes `Actor::creature`, the body (`actor_derived.rs` `Inputs::creature`). The trait system
  **extends** it with no new code path: the body's traits are the base of the set, and the guard
  remakes the set when the body changes. A sheep is not `sapient`. (The forms today are the bear
  and the sheep: no form is airborne yet.)
- **Races**: `RaceDef::tags` (`content/race.rs:348`) is **removed**. All ten races say only
  `tags = ["sapient"]`, which the `player` creature already carries, so the key adds nothing. The
  race is also not an input of the edit guard (`Actor::derive` sees the actor and the content;
  the race comes from `WorldState::race_of`), so keeping it would need a new input. A race that
  one day differs in a trait gets it through a racial talent's grant (§2.4), which is an input.
- **The player** is the creature `player` (`traits = ["breathing", "sapient"]`). Nothing special:
  the same set, the same query. `World::is_rooted`'s "never the player" clause goes, with a load
  check in its place: a status's `form` may not name a `rooted` type.

### 1.5 Items, objects, terrain, other "tags"

- `ObjectDef` has 6 booleans and no tags; `ObjectDef::flies` (`content/object.rs:699`) is about
  missiles. Not the same idea; **untouched**.
- Terrain's undeclared kind is #3634 (one declared form per terrain). **Untouched**: a terrain
  has one form, a creature has many traits.
- Background `tags` (`background.rs`), spell tags (`spell.tags`) and the lexicon kind `item_tag:`
  are other things with the same word. **Untouched**, and the rename of §4.4 does not reach them.

## 2. The system

### 2.1 The registry: `assets/data/traits/`

One registry for kinds and qualities. A split would have to file each of the 46 words (`archer`
and `breathing` have no obvious side), the same data lists name both sorts (spell `only`,
offerings, templates' `needs`), and implications run from kind to quality (`undead` to
`mindless`), which needs one namespace. Here no trait carries a rule of its own: each is a bit a
`World` method asks.

One file per trait, named by its id, as creatures are (a roster PR that adds a kind adds a file
and edits no shared one). Notes in `assets/data/traits/README.toml`.

```toml
# assets/data/traits/incorporeal.toml
[[trait]]
id = "incorporeal"
means = "It has no solid body: it passes through walls and shut doors and may stand inside them."
implies = ["weightless", "web-proof", "no-vitals"]

# assets/data/traits/goblin.toml
[[trait]]
id = "goblin"
```

| Key | Meaning |
|---|---|
| `id` | the word data and action text use; `content/tag.rs::check`'s form (no `:` or whitespace) |
| `means` | optional: one sentence, the wiki's words (as `crystals.toml` holds the wiki's words); never shown in the game. A kind (`goblin`) has none and is listed by its creatures only. This is the whole difference between a kind and a quality |
| `implies` | traits every bearer also has; optional |

Load checks (`content/traits.rs`, new), each an error naming the file:

- an id declared twice; an `implies` naming no trait; an implication cycle;
- more than 256 traits;
- a `Trait` variant (§2.3) no file declares, when any trait file is loaded;
- a word in any creature's, status's, unique's or talent's trait list, or in any data list of
  §1.2, that no file declares. There is no exception for fixtures.

**Fixtures.** Of the test files, 441 build on `ContentFiles::builtin()` and get the real
registry. 42 build bare content, and 10 of those name a tag or a replaced field
(`incorporeal_tests.rs`, `door_trap_tests.rs`, `rooted_tests.rs`, `ai_tests.rs`,
`summon_tests.rs`, `shoot_tests.rs`, `door_tests.rs`, `companion_tests.rs`,
`alignment_tests.rs`, `voice_tests.rs`). A bare fixture that names a trait inserts the built-in
`traits/` files through one `test_support` helper, so its ghost has the game's implications.
Bare content that names no trait loads without the folder; there the `Trait` variants exist with
no bearer.

"A trait nothing bears, grants or is implied into" is **not** a load error (a fixture or an
overlay with three creatures would strand `goblin`); it is one test over the built-in content.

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
pointless line). It cuts the type's own closure only: a trait granted at run time is not refused
by it. It is the one exception mechanism, and replaces `mind = true`.

### 2.3 Effective traits and the query

```rust
pub struct TraitId(u8);                 // a place in the set
pub struct TraitSet([u64; 4]);          // Copy, 32 bytes
pub enum Trait { Airborne, Incorporeal, Weightless, /* §3 */ }   // the traits rules name; Into<TraitId>

impl World   { pub fn has_trait(&self, id: ActorId, t: impl Into<TraitId>) -> bool }  // gone actor: false
impl Actor   { pub fn is(&self, t: impl Into<TraitId>) -> bool }     // the same bit, actor in hand
impl Content {
    pub fn kind_has(&self, c: CreatureId, t: impl Into<TraitId>) -> bool;
    pub fn kinds_with(&self, t: TraitId) -> impl Iterator<Item = CreatureId>;  // table order
    pub fn trait_id(&self, id: &str) -> Option<TraitId>;
    pub fn traits(&self) -> &[TraitDef];                                       // registry order
}
```

- **`Trait`** is the list of traits the rules name in code: a variant per row of §3, so a rule
  cannot misspell one. Its discriminant is its bit. Data-only traits (`goblin`, `archer`) take
  the bits after, in file path order, and are reached by the `TraitId` a data list resolved at
  load. Bit places are never saved or hashed.
- **`World::has_trait`** is the one question about an actor in play; `Actor::is` is the same
  read where the rule already holds the actor. `World::flies`, `swims`, `is_rooted`, `rooted`,
  `is_undead`, `Actor::invisible`, `ice_holds`, `wades_free`, `Content::has_mind`, `has_eyes`,
  `has_vitals`, `incorporeal`, `has_tag` and `body_has_tag` are deleted.
- **`Content::kind_has`** is for a question about a type (§1.2's second row). `kinds_with`
  replaces `Content::tagged` (its campaign filter `tagged_in` becomes a parameter's filter at
  the two callers), and `traits()` replaces `Content::tags()`; about 15 callers
  (`content/quest_roll.rs:172,323,404`, `content/foes.rs:52`, `content/spell_def.rs:1755`,
  `content/piety.rs:344`, `content/sound/map.rs:545`, the wiki).
- **The effective set, in order**:
  1. the body type's stored set (`actor.creature`);
  2. the `grants` of every status on it and every unique it wears;
  3. the `grants` of every talent it holds, read from the talents' sum.

  The talents' sum itself reads a trait: `Actor::slotted` (`world/turn/actor.rs:325`) asks
  `sapient` to decide which talents count. So `slotted`, `body_refuses`
  (`world/health/form.rs:113`) and `shed_unfitting` (`world/character/polymorph.rs:123`) ask the
  **body type's set** (`kind_has`), as they ask the type's tag today, and the effective set never
  depends on itself.
- **Where it lives**: a fifth derived number in `Derived` (`world/turn/actor_derived.rs:125`,
  beside `speed`, `stats`, `max_hp`, `max_mana`). Its inputs (`creature`, `effects`,
  `inventory`, talents) are already locked inputs that `Actor::edit` remakes the numbers from;
  `World::assemble` makes them on load; `Derived::same` compares the set too, so
  `World::check_derived` asserts it fresh in debug builds. No new input, no new chokepoint.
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
| a talent, boon or template | while it is held and counted (`slotted`) | the talents (already saved) |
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
`docs/dev/creatures.md` "Derived numbers"). The registry starts near 67 traits (46 words, 27
variants, 6 of them existing words); 256 bits leaves room for a word per tribe, where 128 would
leave about 60.

**The gate**: `cargo xtask bench-turns` on release builds of `main` and the branch, alternated,
several runs each, reported as `case | main | branch | how measured`; no row may move beyond the
runs' spread. The Linux box is unavailable through 2026-12-20: the run is on the Mac, scheduled
by the integrator, or on the Linux box from 2026-12-21. The two are never mixed in one table. If
a row moves, the fallback is a 128-bit set (16 bytes).

### 2.6 What the player perceives

Traits are never listed in the game: hidden facts stay hidden, and the wiki states them. The
snapshot gains no field.

- `SeenActor::has_tag` becomes `SeenActor::is(TraitId)`: `kind_has` of the type it is **shown
  as** (`SeenActor::creature`, already in the snapshot), with the `breathless` exception as
  today (a mirror's image draws no breath). Its two readers (the sound map,
  `content/sound/map.rs:706`; breath particles, `crates/ascmearc/src/ui/creature_particles.rs:124`)
  ask about the shown type and need no grant.
- A granted trait is therefore not in the snapshot at all, which cannot leak. A reader that one
  day must show a grant adds a field then, cut to grants from sources the snapshot already
  shows (`View::effects_of`, visibly worn uniques).
- `perception/actors.rs:54` (the cold draught of a shadowy thing near) reads the trait from the
  concealed actor while the snapshot is built, as it reads the boolean today.
- No new screen, line or look-screen clause.

### 2.7 The wiki

| Table | Page | Rows | Columns |
|---|---|---|---|
| `creature_kinds` (today's `creature_tags`, `xtask/src/wiki/creatures.rs:291`) | stays on `wiki/src/quests.md`, where quests point at it | traits without a `means` | Kind, Said, Sworn foe or bane, Creatures |
| `creature_traits` | new `wiki/src/creature-traits.md` | traits with a `means` | Trait, What it means, Also makes it (the implied traits), Creatures |
| `granted_traits` | the same new page | traits some source grants | Trait, Given by (statuses, items, talents, by name) |

Rows on the new page are anchored `trait-<id>`. Its short prose says what a trait is and that a
creature can gain one for a while. The existing derived tables read `Content::kind_has` instead
of the fields (`swimming.rs:27`, `weather.rs:34`, `surprise.rs:281`,
`creatures.rs:156,427,587,1201,1570`, `companions.rs:146`, `familiars.rs:44`, `terrain.rs:149`,
`animated.rs:212`, `ending.rs:59`). `wiki/TERMS.md` maps the rule traits to their rows. The
trap, ice, snow and room pages change where §4.3 changes a ghost.

## 3. The traits the rules name (`Trait`)

"Implied by" is data in the implying trait's file; it is listed here to show today's rules
carried over exactly.

| Trait | Means (for the rule that asks) | Implied by | Replaces |
|---|---|---|---|
| `airborne` | it keeps above the ground and the water | | `flies` |
| `incorporeal` | no solid body: passes through solid terrain | | `incorporeal` |
| `weightless` | it presses on nothing under it | `airborne`, `incorporeal` | the `phases` clauses of `creature_steps`; the ad hoc pairs in `zone_trips`, `tread_snow` |
| `web-proof` | no web catches it | `airborne`, `incorporeal`, `spider` | three clauses of `catchable`; `at_home` |
| `aquatic` | deep water is open to it | | `swims` |
| `water-walker` | water and ice bear it | (granted) | status `ice_holds` |
| `wades-free` | wading costs it a plain step | (granted) | status and talent `wades_free`; `Swimmer`'s wading |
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

27 variants; 6 are words creatures carry today (`undead`, `fiend`, `sapient`, `breathing`,
`mimic`, `eyeless`). Every other trait (`goblin`, `archer`, `spider`, `tower_wizard`, ...) is
data only.

## 4. The migration: one PR

### 4.1 Ground rules, site by site

Function names are the enclosing function at 27efb1be5. "Ghost" marks where an incorporeal,
non-airborne creature behaves differently after the PR.

| Site | Asks today | Asks after | Ghost |
|---|---|---|---|
| `creatures/ai.rs:701` `creature_steps` (skips `tread`) | `phases` (the wall-walking read) | nothing: the clause is deleted, `tread` decides | same (already spared) |
| `creatures/ai.rs:717` `creature_steps` (skips `step_onto_trap`) | `phases` | nothing: the clause is deleted, `step_onto_trap` decides | no trap, as today; **an unstable room now warps it** (below) |
| `fixtures/trap.rs:81` `step_onto_trap` | `flies` | `weightless` | **springs no floor trap on any path**: a swap (`people/talk.rs:636` `swap_places`) too (owner) |
| `fixtures/trap.rs:97` `warp_step`, inside `step_onto_trap` | nothing (a ghost never got here on its own step) | nothing | **warped**, as a flyer is: the warp is the room's, not a trap's |
| `levels/ice.rs:451` `tread` | `flies` | `weightless` | **ice never gives under it on any path**: a swap (`talk.rs:616`) too |
| `combat/weapon_active.rs:433` `stops_at`, the trap and ice stop | `flies` | `weightless` | **a drive carries it over a trap or ice** |
| the same, deep water under a drive | `flies` | `airborne` | same |
| `levels/ice.rs:467` `tread`, `:686` `shock`, `levels/swim.rs:200` | `ice_holds` | `water-walker` | same |
| `levels/ice.rs:537` `after_tread` (water quenches) | `!flies` | `!airborne` | same |
| `levels/ice.rs:694` `shock` (dropped into the water) | `!flies` | `!airborne` | same |
| `magic/zone.rs:490` `zone_trips` | `incorporeal \|\| flies` | `weightless` | same (already spared) |
| `levels/snow.rs:78` `tread_snow` (the print) | `flies \|\| incorporeal` | `weightless` | same (already spared) |
| `turn/schedule.rs:349` `priced_step`, the snow surcharge | `flies` | `weightless` | **snow no longer slows it** |
| `noise.rs:479` `plain_noise` (the terrain's `step_noise`) | `flies` | `weightless` | **its steps sound the same on every terrain** |
| `turn/schedule.rs:343` `priced_step`, the terrain's step price | `flies` | `airborne` | same |
| `turn/schedule.rs:357-359` (wading is free) | `flies`; `swimmer`, `wades_free`, `swims` | `airborne`; `wades-free`, `aquatic` | same |
| `levels/web.rs:162-165` `catchable` | not incorporeal, not `flies`, no `at_home` tag | `!web-proof` | same (already spared) |
| `magic/zone.rs:429` `zone_burns`, `:470` `zone_fouls` (rime) | `flies` | `airborne` | same |
| `levels/fire.rs:422` `fire_burns`, `:471` `fireproof` | `flies` | `airborne` | same |
| `levels/swim.rs:119` `opens_to` | `swims \|\| flies \|\| afloat_in` | `aquatic \|\| airborne \|\| afloat_in` | same |
| `magic/spell_arc.rs:118,130` `spell_type_spreads`, `:157` `conduct` | `!flies` | `!airborne` | same |
| `levels/travel.rs:192` `player_moves` | `swims` | `aquatic` | same |

**Each thing on the ground is asked one way.** What weight does asks `weightless`: a trap's
plate, ice giving, slick footing, and snow in full (the print *and* the surcharge, since snow
slows by being sunk into) and the sound a foot draws from the ground. What being *in* something
does asks `airborne`: fire and rime on the ground, water (wading, the quench, conduction, deep
water), and rough ground's price (brush and rubble are stood in, not on). A ghost's own
`footsteps` loudness still applies; only the terrain's share goes.

One consequence, harmless: `tread` returns for a `weightless` stepper before its skin-of-ice
branch (`ice.rs:451-463`), so a ghost wading leaves a skin of ice whole.

A ghost that should drift over water lists `airborne` in its file; that is a roster choice per
type, not part of this PR.

Left as they are, as `flight.rs` says today: door and chest traps (sprung by hand), clouds, a
spell's or a breath's fire, the brink terrains.

**Player-only ground rules ask nothing today**, because the player can be neither airborne nor
weightless yet. They go in the new site list in `docs/dev/creatures.md` marked so, each with the
trait it must ask in the PR that first grants one to the player:

| Site | Rule | Must ask, with the first grant |
|---|---|---|
| `fixtures/collapse.rs:28` `collapse_step` | a floor gives way | `weightless` |
| `health/disease.rs:125` `wade` | wading and its disease | `airborne` |
| `levels/swim.rs:98` `swimming`, `:192` `swim_check`, `:266` `dive_in` | the player in deep water | `airborne` |

### 4.2 Every other rule site

| Site | Asks today | Asks after |
|---|---|---|
| `creatures/rooted.rs:22` `is_rooted` and its callers: `rooted_plan`, `rooted_stride`, `combat/weapon_active.rs:396`, `magic/rod.rs:215`, `magic/miscast.rs:340`, `fixtures/trap.rs:564` `teleport_to`, `people/talk.rs:581` `refusal`, `magic/spell_type.rs:123,134`, `magic/spell_rule.rs:200` `driven`; `levels/stair_followers.rs:69` `may_follow`; `allies/ally.rs:624` `follow_along` | `rooted` | `rooted` |
| `creatures/ai.rs:555` `route`, `:663` `creature_steps` | `opens_doors` | `opens-doors` |
| `creatures/ai.rs:557,661` (passing through solid cells); `creatures/incorporeal.rs:70` `wall_defence`; `levels/travel.rs:146`; `combat/shoot.rs`; the spawn check | `Content::incorporeal` | `incorporeal` (and the `wall_defence` field) |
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
| `turn/actor.rs:325` `slotted`; `health/form.rs:113` `body_refuses`; `character/polymorph.rs:123` `shed_unfitting` | tag `sapient` of the type | `sapient` of the body type (`kind_has`, §2.3) |
| `creatures/mimic.rs:50` `slips` | tag `mimic` | `mimic` |
| `allies/tame.rs:82` `start_tame`; `beside.rs:297` `fits` | `tameable` | `tameable` |
| `combat/fight.rs:1486` `dies`; `crafting/crystal.rs:191` `crystallise`; `Content::corpse_of`; `content/drops.rs:175`; `content/layer_boss.rs:20`; `content/load_items.rs:311` | `corpse`, `everlasting` | `no-corpse`, `everlasting` |
| `character/template.rs:17,27` `body_has_tag`, `may_bear` | type and race tags | the effective set |
| `magic/describe.rs:349,388,390` | the status's four flags | the status's `grants` |
| the data-keyed readers of §1.2 | `has_tag`, `tags.contains` | as §1.2's table says, row by row |
| `dump/actors.rs:188-296`, `dump/json.rs` | the fields | the traits |

### 4.3 Behaviour that changes

Only an incorporeal creature's. At `main` its **own step** already springs no trap and breaks no
ice, so those are not changes and a test of them would not fail first. What changes:

| # | Change | Why | Red test goes through |
|---|---|---|---|
| 1 | swapped onto a trap by the player, it springs none | owner; today only its own step is spared | `swap_places` |
| 2 | swapped onto ice, the ice holds | the same reason as its own step | `swap_places` |
| 3 | a knockback, shove or push carries it over a trap or ice | nothing presses | `stops_at` |
| 4 | an unstable room warps it when it steps | the warp is the room's and takes a flyer today; a ghost skipped it only because the `phases` clause skipped the whole call | `creature_steps` in an unstable room |
| 5 | snow does not slow it | snow is asked one way (§4.1) | `priced_step` |
| 6 | the terrain does not change the sound of its steps | the ground's sound is asked one way | `plain_noise` |

Everything else is the same answer from a different read. The migration proves that with one
test over all built-in content, written before the fields are deleted: for every creature type,
the old readers and the new set agree (`flies` ⇔ `airborne`, `has_mind` ⇔ not `mindless`,
`has_vitals` ⇔ not `no-vitals`, every tag ⇔ its trait, ...). The test is deleted with the old
readers in the same PR.

### 4.4 Data

- New: `assets/data/traits/` (about 67 small files and a README).
- Every creature file (375 with the campaigns'), `assets/data/animated.toml` and
  `assets/data/mimics.toml:42`: `tags` and the fields of §1.1 become `traits`, `lacks`,
  `wall_defence`. A script does it; its output is checked by §4.3's agreement test.
- `assets/data/races.toml`: the ten `tags` lines go. Three statuses and one unique take
  `grants`; Undertow's `wades_free` and every `swimmer` talent take a `trait` effect (§1.3).
- Deleted: `assets/data/rules/mind_and_eyes.toml`; the keys `no_vitals`, `at_home`, `unholy`.
- **The rename `tag:` to `trait:`**, for creature traits only: a kill quest's
  `target = "tag:goblin"`, `KillTarget::Tag`, the lexicon kind `tag:<id>` (one file per
  language, `assets/lang/*/lexicon/tag.toml`) and the action text `quest_roll:ID:tag:goblin`.
  Measured by the reviewer: 126 lines in 61 Rust files (mostly tests), 8 asset lines,
  `docs/dev/cli.md`. `traits = ["goblin"]` beside `target = "tag:goblin"` would be two words for
  one thing. Background tags, spell tags and `item_tag:` keep their word (§1.5).
- **The lexicon checker** (`xtask/src/lang/words.rs:23`) today asks every language for a word
  per tag a creature carries, and CI runs `--strict fi`. After the migration creatures also
  carry `opens-doors`, `no-corpse`, `lurker` and the rest, which no line ever says. The rule
  becomes: **a language owes a word only for a trait that speaking data names**, which is a
  kill-quest target or tag pick (`quest.rs`, `quest_roll.rs`), a kind in `rules/foes.toml` (banes
  and sworn foes), a law's kind (`rules/laws.toml`), and a piety kill line. The 46 existing
  entries stay in the files (the checker may stop asking for some, such as `breathing`); no
  Finnish word is added for a quality.

### 4.5 Code deleted

- Files: `content/tag.rs`, `content/mind_and_eyes.rs`, `world/creatures/flight.rs` (its site
  list becomes `docs/dev/creatures.md`'s).
- `CreatureDef`: the fields of §1.1 marked replaced, `Incorporeal`, `Invisible::Innate`.
  `RaceDef::tags`.
- Sources: the status fields `unseen`, `sees_unseen`, `ice_holds`, `wades_free`; the unique's
  `invisible`; the talent effect `WadesFree` and `MovementMods::swimmer`'s read at
  `schedule.rs:357` (the effect keeps its disease half).
- Proxies: the two `phases` clauses at `ai.rs:701,717`; the `animated.is_none()` clauses of
  `has_mind`, `has_vitals` and `living`; `is_rooted`'s player clause.
- Readers: those §2.3 lists, with `Content::tagged`, `tagged_in` and `tags()`.
- xtask: the spelled tags of `xtask/src/wiki/creatures.rs:327-371` and `dungeons.rs:409` go
  through `Content::trait_id` (an error when missing); `xtask/src/lang/words.rs` takes the rule
  of §4.4.

### 4.6 MAPGEN, saves, replays

- **MAPGEN**: no bump. The generators read creature types through pools
  (`content/monster_pool.rs`, `mapgen/population.rs:114`), whose members and order are the same,
  and bit places are in no draw. The mapgen snapshots and `cargo xtask gen-vast --check` must
  pass unchanged; a moved level is a bug in the migration.
- **Saves**: nothing new is saved. A saved kill quest's `KillTarget::Tag` is renamed, with no
  shim (saves are pinned to the version).
- **Replays and the state hash**: `Derived` is never hashed. A replay that takes a ghost through
  one of §4.3's six cases diverges, as intended.

### 4.7 Docs in the same PR

`assets/data/creatures/README.toml` (the tag list becomes a pointer to `traits/`),
`docs/dev/creatures.md` ("Flying", "Rooted", "Incorporeal", "Minds and eyes", "Derived numbers",
and a new "Traits" with the site list, the player-only rules included), `docs/dev/quests.md`
"Creature tags", `docs/dev/surprise.md`, `docs/dev/audio.md`, `docs/dev/content.md`,
`docs/dev/localization.md` (the checker's rule), `docs/dev/cli.md` (the action text), `spec/`
where it says what a ghost or a flyer does, and the wiki (§2.7).

## 5. What this adds, counted

| Added | Count |
|---|---|
| Data folder | 1 (`assets/data/traits/`) |
| Creature keys | 3 in (`traits`, `lacks`, `wall_defence`); 16 out. Race keys: 1 out |
| Keys elsewhere | `grants` on status and unique, a `trait` talent effect; 6 bespoke flags out |
| Types | `TraitId`, `TraitSet`, `Trait` |
| Functions | `World::has_trait`, `Actor::is`, `Content::kind_has`, `kinds_with`, `trait_id`, `traits`; about 17 readers out |
| Derived state | one field in `Derived` (the fifth), at the existing guard |
| Load checks | the registry's (§2.1); a form may not be `rooted` |
| Wiki | one page, two generated tables; the kinds table stays |
| Saved state, snapshot fields, settings, screens, content | none |

## 6. Decisions taken, and what was refused

| Decision | Refused alternative, and why |
|---|---|
| `incorporeal` implies `weightless`, not `airborne` | Implying `airborne` would let every ghost cross lakes and ignore ground fire: a wide gameplay change the owner did not ask for, and it would make incorporeality decide ground contact, which the owner rejected. `airborne` stays a per-type line |
| A ghost is warped by an unstable room | Keeping it spared needs an incorporeal clause at the warp, and a flyer is already warped: the room moves what is in it |
| Snow and the ground's sound ask `weightless` | Asking `airborne` there leaves a ghost with no print in snow that slows it |
| Rules name a `Trait` variant; data names an id | Ids resolved by name at each rule (`content/required.rs` style, 27 `Option`s) can be `None` in a fixture and make every rule handle it; a string at the rule site is the typo this issue removes |
| `lacks` for exceptions | Listing `mindless` on every mindless type by hand loses "every vermin is mindless" for the next roster PR; a per-trait `mind = true` field is today's shape |
| Implications on the implying trait's file | A list on the implied trait (`mindless = [...]`) is the shared file every roster PR would edit |
| One registry for kinds and qualities; a kind is a trait without `means` | Two systems need two queries and a rule for which word goes where (§2.1) |
| Data lists about a living actor see grants; lists about a type do not | Sending all of them to the type would make a granted trait invisible to banes and spell `only` while the rules beside them see it |
| No self-declaring words in fixtures | A bare fixture's ghost would lack `weightless` and run different rules from the game |
| The race is not in the set | It is not an input of the guard, and no race differs in a trait today |
| No trait set in the snapshot | Both readers ask about the shown type; 32 bytes per seen actor for nothing |
| A 256-bit set in `Derived` | A sorted `Vec` allocates per actor and compares in a loop; `docs/dev/optimizations.md` says to store derived state at its chokepoints, not in a lazy cache (#3402 against #3376) |
| `unique`, `stray`, `dread`, `grades` stay fields | They are draws' bookkeeping (§1.1). Moving one later is a registry file and a reader |
| No trait-removing source, no levitation content | Nothing needs them today; both fit the same guard when something does |

## 7. Not verified

- The enclosing function names in §4 were taken by a script (nearest `fn` above the line) and
  spot-checked, not each read.
- The fixture counts (441, 42, 10), the tag count (46) and the rename's size are the design
  reviewer's measurements, not re-run here.
- The exact set of "speaking data" for the lexicon rule (§4.4) was listed from the readers of
  `Content::tag_phrase` and `tag::spoken` found by search, not traced line by line; the
  migration confirms it by the checker asking for no word the lexicon lacks today.
- No benchmark was run. §2.5 is reasoning; the gate there is the measurement.
- MAPGEN "no bump" was reasoned, not run.
- Whether a tracked replay or snapshot takes an incorporeal creature through one of §4.3's six
  cases was not checked; such a snapshot changes.
