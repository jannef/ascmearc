# Rage: an ability you fly into

Design document (2026-12-05) for #2994, **not yet approved**. Written against `origin/main` at
4c3bee87d. It replaces the rejected #2973. Nothing here is built yet; §8 splits it into PRs. Every
number is data, never a code constant. The game keeps the numbers hidden; the wiki states them
exactly.

The Berserker class is not the subject. It appears only where the owner put it: it gets the Rage
talent at level 1.

## 0. The owner's direction (2026-12-05, from #2994)

- **The model is D&D's rage**, an ability you activate: "d&d its an activatable ability of barbarian class - our model".
- "berserker gets the rage talent level 1 with ability to fly into rage."
- "stripping the rage enhancement talents out from the berserker class, and into pickable talents. This might change. some might be in the end pickable, some might come from other sources."
- "One other source could be a profane gift ... i think lesser is fine."
- "while enraged, cannot read scrolls or books, use consumables, use ranged weapons (throw is fine), cast spells nor activate non-aggressive melee abilities".
- "when a character with ability to rage suffers a big hit, they should make a willpower test to resist flying into automatic rage".

## 1. Summary

| Question | Answer |
|---|---|
| Rage as an ability | It already is one: `use:rage` from the abilities menu, taking a wait's time. Raging and the frenzy stance stay, and so does the rage pool that burns down unless fighting feeds it. No new cost. §2 |
| Downsides | All on the Raging status's `blocks` list, the one existing mechanism. It adds `decipher`, `eat`, `drink`, `shoot` and a new action kind, `hold_back`. A potion counts as a drink. Throws stay free. §3 |
| Non-aggressive | A fighting ability that strikes no foe: Shield wall, Veteran's wind, Second wind, Step of the wind, Stillness. They are priced as `hold_back`. §3.2 |
| Involuntary rage | Harm from another that takes at least a third of your maximum hit points calls for a Willpower check, 2d12 + modifier against 12 (`data/rules/rage.toml`). A failed check starts a free rage. Raging or Exhausted: no check. §4 |
| Talents | All seven are kept. Each becomes a Might pick that needs Rage at the level the berserker table gives it today. Battle-scarred's raging part moves into Wild guard. §5 |
| Other sources | One lesser mixed profane gift, *Fury-hearted*, gives Rage. Beornhama and the Howl need no change. §6 |
| Monsters | None rages. The status rules already apply to anyone; nothing gives a creature Rage. §7 |

## 2. Rage as an activatable ability

What exists today, and what this design keeps:

| Part | Today (file:line) | Design |
|---|---|---|
| Flying into it | The Rage ability, `use:rage` (`world/classes/rage.rs:17-24`): it grants the `rage` pool and with it the Raging status, for a wait's time (`rage.rs:23`). Had by whoever holds a `rage` talent effect (`talent.rs:402`, `talents/rage.toml:7`) | Kept |
| What it gives | Raging: Strength +2, Toughness +2, Intelligence −2 (`status/120-raging.toml:11`). Your own rage puts you in the frenzy stance and holds you there: to-hit +2, damage +4, Dodge −6, a step away from a foe costs 150 % (`stances.toml:35-44`, `world/combat/frenzy.rs:20-28`, `50-58`) | Kept |
| How long | The pool starts at 12 and loses a point every base turn. Being struck builds 1, a critical 2, a kill 3, up to 20 (`resources.toml:49-60`). This is D&D's "it ends if you neither attack nor are hit" turned into a pool: a fight keeps it going, quiet lets it burn out | Kept |
| How it ends | At 0 the pool ends, and Raging with it (`resources.toml:57-58`). A cure that ends Raging ends the pool too (`resources.toml:33-35`) | Kept. It cannot be ended at will (owner question Q1, §9) |
| What it costs | Nothing to start but the time. The price comes after it | Kept. No uses per rest and no new pool: the aftermath and the refusals (§3) are the price |
| After | Exhausted for 150 s (25 base turns), Strength −1 (`status/130-exhausted.toml:6-7`). No rage while Raging or Exhausted (`ability.rs:1395-1401`, `class_cooldown`) | Kept |

**What goes:** nothing of the mechanism itself. These go:

- the class gates `needs = { class = "berserker" }` on Battle trance and Wild guard
  (`talents/battle_trance.toml:6`, `wild_guard.toml:6`);
- the five rage rows of the berserker's table (`classes/01-berserker.toml:26,28,30,31,33`;
  `rage` stays at level 1, line 24);
- Battle-scarred's raging part (`talents/battle_scarred.toml:7`). All of these move as described
  in §5.

The text that says "only a berserker" also changes: `spec/10-combat.md:40`, the comments at
`stances.toml:4-5` and `content/stance.rs:7-8, 29`, and `wiki/src/rage.md`.

## 3. While enraged: what is refused

### 3.1 Where each rule is enforced

The Raging status already refuses actions through its `blocks` list (`status/120-raging.toml:12`:
`read`, `study`, `cast`). Before any action, `World::refuse_blocked` (`world/health/buff.rs:39-48`)
maps it to an `ActionKind` (`kind_of`, `buff.rs:52`) and refuses it with no time spent: "You
cannot {doing} while {status}." (`assets/lang/en/messages/health.toml:23`). The abilities menu
greys out the same abilities, shown as `Unavailable::While` (`ability.rs:1365`; weapon actives at
`ability.rs:1473`). Every rule below is a word added to that list. The only exceptions are the
two small code changes marked *code*.

| Owner's item | Action kind | Today | Change | The player is told |
|---|---|---|---|---|
| Scrolls | `read` (`buff.rs:80`) | blocked | none | "You cannot read while raging." |
| Books (grimoires) | `study` (`magic/read.rs:50`) | blocked | none | "You cannot study while raging." |
| Making out a scroll (Decipher) | `decipher` (`buff.rs:88`) | free | add `decipher`: it is reading | "You cannot decipher while raging." |
| Consumables: food, herbs | `eat` (`buff.rs:79`) | free | add `eat` | "You cannot eat while raging." |
| Consumables: potions | today `eat`: a potion goes through the meal path (`world/health/eat.rs:82,108`) | free | *code*: `kind_of` reads a potion as `drink`, as `read_kind` reads a grimoire as `study` (`magic/read.rs:47-53`); add `drink` (a healing spring's drink is refused too) | "You cannot drink while raging." |
| Ranged weapons, wands, rods | `shoot` (`Action::Fire`, `buff.rs:71`; a wand or rod is fired from the missile slot, `magic/zap.rs:1-3`, `magic/rod.rs:1-3`) | rods blocked (they read `cast`, `rod.rs:107`) | add `shoot` | "You cannot shoot while raging." |
| Throwing | `throw` (`buff.rs:72`) | free | none ("throw is fine"). A flask is thrown too; see owner question Q2 | n/a |
| Spells, and anything paid in mana | `cast` (`spend_mana` refuses, `magic/mana.rs:104`) | blocked | none | "You cannot cast spells while raging." |
| Non-aggressive melee abilities | new `hold_back` (§3.2) | free | *code*: a new `ActionKind`; add `hold_back` | "You cannot hold back while raging." |

The owner's list is the whole list. Everything else stays allowed while raging: prayer, songs,
Heal, kicks, Charge, War cry, stairs, picking things up, changing gear.

The refusals sit on the **status**, not on the talent. They therefore hold for every rage: one
you chose, one forced on you (§4), and Beornhama's lent rage (§6).

### 3.2 "Non-aggressive", against the real list

**Rule:** an ability of close fighting is *aggressive* when it strikes or threatens a foe, and
*non-aggressive* when it does something only for you. The non-aggressive ones are priced as a new
action kind, `hold_back` (`data/actions.toml`, `hold_back = 1000`: a wait's price, so no timing
changes). Raging blocks `hold_back`. A new kind is the smallest change that works: they are all
priced as `wait` today, and blocking `wait` would also block resting, War cry, and Rage itself
(`buff.rs:58`, `content/class.rs:699-705`).

| Ability | Where it comes from | Priced as today | Verdict |
|---|---|---|---|
| False lead, Hip throw, Lunge, Mighty swing, Shield rush, Staff sweep, Sunder, Vital strike, Whirl | weapon actives, `energy.action = "melee"` (`data/weapon_abilities/*.toml:10`) | melee | aggressive, allowed |
| Shield bash | everyone's (`ability.rs:1072`) | melee | aggressive, allowed |
| Smite, Branding/Wrathful/Banishing smite, Stunning strike, Quivering palm, Roundhouse | class actives (`content/class.rs:706-712`) | melee, kick | aggressive, allowed |
| Charge | class active (`class.rs:721`) | step, with a blow at the end | aggressive, allowed |
| War cry | class active, paid in rage (`talents/war_cry.toml:7`) | wait | aggressive (it frightens foes), allowed |
| **Shield wall** | weapon active, `energy = { action = "wait" }` (`weapon_abilities/shield_wall.toml:10`) | wait | **non-aggressive**: data change to `hold_back` |
| **Veteran's wind** | class active (`class.rs:701`) | wait | **non-aggressive**: `ClassActive::cost` gives `HoldBack` |
| **Step of the wind**, **Stillness** | class actives (`class.rs:704-705`) | wait | **non-aggressive**: `HoldBack` |
| **Second wind** | talent active (`ability.rs:1071`; `Action::UseTalent`, `buff.rs:58`) | wait | **non-aggressive**: `HoldBack` in both places |
| Gap shot, Piercing shot, Volley | weapon and class actives, `shoot` | shoot | refused already, as ranged weapons |
| Lay on hands | class active, `cast` (`class.rs:713`) | cast | refused already, as spells |

## 4. Involuntary rage

**Who:** whoever can rage: holds a `rage` talent effect (the Rage ability, `talent.rs:402`), from
any source.

**The big hit**, in `data/rules/rage.toml` (new):

```toml
# A harm by another that takes at least 1/big_share of your maximum hit points (3: a third).
big_share = 3
# The Willpower check against flying into a rage: 2d12 + your Willpower modifier against this.
difficulty = 12
```

- *Harm by another*: `Harm::Actor(by)` with `by` someone else. That covers blows, shots, throws
  (`world/combat/fight.rs:1173`), spells (`world/magic/spell.rs:602`), and a trap someone set
  (`world/fixtures/trap.rs:347`). It does not cover statuses, falls, fire on the ground, or
  starving (`fight.rs:196-228`).
- *At least a third* counts what you actually lose after Protection, resistance, and Immune to
  pain, in the one place hit points go down: `World::hurt` (`fight.rs:1332`). The check runs
  there, beside the Beornhama check `rage_wakes` (`fight.rs:1375`) and after it, once you are
  still alive.
- This share is rage's own number. The blood and weapon-trigger "big hit" is the same third
  (`rules/blood.toml:17-19`, `combat.rs:700-703`), but rage can be tuned apart from it. Merging
  the three is out of scope.

**The test:** `check::check` (`check.rs:67`): 2d12 + `Actor::check_modifier(Willpower)` (the
score's modifier plus talents such as Iron will, `world/turn/actor.rs:507`) against
`difficulty`. It uses one keyed draw (`draw!(self, "rage/provoked/{key}")`, as in
`world/skills/song.rs:175`). With modifier 0 the check is made 62 % of the time (2d12 ≥ 12 in 89
of 144 cases).

- **Failed:** the rage begins as the ability would begin it, through
  `grant_resource_with_status` (`world/character/resource.rs:169`): Raging's start line, "You fly
  into a rage!", then the frenzy. It is free and takes no time; the blow comes in someone else's
  turn.
- **Made:** "Your blood rises, but you master it." (one new line). It tells the player a test
  happened, never its numbers.
- **Can't rage now:** if the Rage ability is unavailable, there is no check and nothing is said.
  That means already raging, or Exhausted (the menu's own rule, `class_cooldown`,
  `ability.rs:1395-1401`). Rage has no other price (§2), so nothing else can be unaffordable.
  Beornhama, unlike this, breaks through Exhaustion (`uniques/beornhama.toml:3-4`). That is its
  power, and it stays its own.

## 5. The enhancement talents

Each one becomes a talent of the Might tree (where Battle trance and Wild guard already are),
taken with a normal pick. It needs **Rage** and the level the berserker table gives it today, so
its power arrives where it was tuned. Rage itself stays a granted `class` talent: the berserker
gets it at level 1 (`classes/01-berserker.toml:24`).

"Needs Rage" must also accept the gift (§6), and a gift cannot be named in `needs.talents`. Talent
needs are resolved before the gifts are loaded (`content/mod.rs:1196-1201`). So a new need key,
`active = "rage"`, is met by holding the class active from any source (`TalentMods::has_active`,
`talent.rs:400-402`). It is shown as "Rage", as a talent need is. Its precedent is Zealot, which
needs the Smite talent (`talents/zealot.toml:6`).

| Talent | Today | Verdict | Needs | Reason |
|---|---|---|---|---|
| War cry | berserker 25, granted (`war_cry.toml:4-5`) | keep, pickable | Rage, level 25 | It is paid in rage (`war_cry.toml:7`), so it is usable only while raging, and it is aggressive |
| Headlong | berserker 12 (`headlong.toml`) | keep, pickable | Rage, level 12 | Pure rage enhancer (`while = "raging"`) |
| Blood frenzy | berserker 40 | keep, pickable | Rage, level 40 | Pure rage enhancer |
| Mighty rage | berserker 50 | keep, pickable | Rage, level 50 | Pure rage enhancer |
| Unstoppable | berserker 60 | keep, pickable | Rage, level 60 | Pure rage enhancer |
| Battle trance | Might pick, berserker only, level 6 (`battle_trance.toml:4,6`) | keep | Rage, level 6 | Only the gate changes |
| Wild guard | Might pick, berserker only, level 6 (`wild_guard.toml:4,6`) | keep, and gains Battle-scarred's raging part: Protection +2 `while = "raging"` | Rage, level 6 | Both are about your guard while raging. Folding it in keeps it pickable without adding a talent (agents add none) |
| Battle-scarred | berserker 6: Protection +1, and +2 while raging (`battle_scarred.toml:7`) | keeps Protection +1 only and stays in the class table | n/a | It is not a rage talent; only its raging part was |

Nothing is dropped. The owner expects some to come "from other sources" later. That is a data
change of one talent's `needs` or a class row, and nothing here prevents it.

The levels these five rows leave empty in the berserker table are for the berserker's own design.

## 6. Other sources of the ability

**A lesser profane gift.** The lesser tier holds 17 drawn gifts, 6 of them mixed (`data/profane/`,
`tier = "lesser"`). A new one, `data/profane/fury_hearted.toml`:

```toml
[[gift]]
id = "fury_hearted"
name = "Fury-hearted"
kind = "mixed"          # the ability, with its refusals and the involuntary rage
tier = "lesser"
weight = 8
description = "A fury lives in you now: you can fly into a rage, and a heavy blow may set it loose whether you will or no."
line = "Something hot and red wakes behind your eyes."
excludes = ["rage"]
effects = [{ kind = "rage", resource = "rage" }]
```

- **Not drawn for one who has Rage already**, or it would be a wasted gift that still counts
  toward the thirteenth. Today `excludes` may name only gifts (`content/profane.rs:303-308`). The
  change lets it name any talent; the exclusion is made symmetric only between gifts. The draw
  already checks any talent held (`world/character/profane.rs:32-40`).
- **Listed under Profane** in the abilities menu: `Ability::source_for` (`ability.rs:974-995`)
  already moves a sign active that only a gift gives into Profane. It gets the same arm for a
  class active.
- The `rage` effect can be taken back cleanly, which `data/profane/README.toml:14-16` requires.
  If another gift takes this one away mid-rage, the pool still runs down and ends.

**Beornhama** (`uniques/beornhama.toml:18`, `world/health/wakes.rs`) needs no change. Its lent
rage brings Raging, so the refusals of §3 apply to its wearer. It does not count as being able to
rage (`lent_pool`, `wakes.rs:43-47`), so it brings no involuntary rage and no frenzy
(`wakes.rs:13`).

**The Howl** gives piety for kills `while = { raging = 1 }` (`faiths/070-howl.toml:20`). That is
the status, so every rage counts: chosen, forced, gift-born, or lent. No change.

## 7. Monsters

The same rules apply, and none rages. Creatures hold no resources (`resources.toml:4`,
`spec/11-magic.md:64`) and no data gives one the Rage effect. The orc berserker's fury is in its
numbers (`creatures/orc_berserker.toml:2`). Raging's `blocks` already hold for any actor that has
the status (for example `world/creatures/creature_cast.rs:83`). This design gives creatures
nothing new.

## 8. Build slices

Each slice is one PR. It writes its tests first and sees them fail. Each test checks one
behaviour and reaches its state by direct setup (`afflict:raging`, `talent:`, a world built in
Rust, `test_support::rig_check` for the one draw).

| # | Slice | Tests (core unless named) | Snapshots | Docs, spec, wiki | en + fi lines |
|---|---|---|---|---|---|
| 1 | **The refusals**: Raging `blocks` += `decipher`, `eat`, `drink`, `shoot`; a potion is a `drink` (`kind_of`, `world/health/buff.rs`) | `world/health/buff_tests.rs`: `a_potion_is_a_drink` (a status blocking `drink` refuses a potion, no time); `a_meal_is_still_eating` (the same status lets food go) | none | `docs/dev/status-effects.md:246` (stale today: it lists `read`, `cast`); `docs/dev/potions.md` "Drinking"; `wiki/src/rage.md`; `status-list` (generated) | Rage talent description (`talents/rage.toml:6`, `fi/data/talent.toml:910-911`) |
| 2 | **Holding back**: `ActionKind::HoldBack`, `hold_back = 1000`; Shield wall's energy; Veteran's wind, Step of the wind, Stillness, Second wind priced as it; Raging blocks it | `world/health/buff_tests.rs`: `a_status_blocking_hold_back_refuses_shield_wall` (weapon path), `..._refuses_veterans_wind` (class path), `..._refuses_second_wind` (talent path), `raging_still_war_cries` | `crates/ascmearc/src/ui/screen_snapshots.rs`: new case `abilities-menu-raging` (Shield wall greyed, Lunge not) | `docs/dev/weapon-abilities.md` (energy actions); `docs/dev/status-effects.md`; `wiki/src/rage.md`, `abilities.md`; actions table (generated, `xtask/src/wiki/actions.rs`) | `doing_hold_back` in `messages/words.toml`: en "hold back", fi "hillitä itseäsi" |
| 3 | **Involuntary rage**: `data/rules/rage.toml`, its loader, `World::rage_provoked` called from `World::hurt` | `world/classes/rage_tests.rs` (new): `a_big_hit_failed_check_rages`, `a_big_hit_made_check_keeps_calm`, `a_lesser_hit_draws_nothing`, `exhausted_draws_nothing`, `without_rage_draws_nothing`, `harm_not_by_another_draws_nothing`; content parse test; one `replay --create`/`--verify` | none | `spec/12-character.md` (a Rage bullet); `docs/dev/resources.md` "Rage"; `wiki/src/rage.md` "When rage takes you" with a tested `> **Example:**` box | `messages/classes.toml` `rage_mastered`: en "Your blood rises, but you master it.", fi "Veresi kuohahtaa, mutta hillitset sen." |
| 4 | **The talents**: need key `active`; the seven talents to Might with the needs of §5; Wild guard takes Battle-scarred's raging part; berserker table drops five rows | `content/talent.rs` tests: `needs_active_is_met_by_the_class_active`, `needs_active_unmet_without_it` | `abilities-menu-war-cry` (it may build its character from the class table; regenerate and read) | `docs/dev/progression.md`, `docs/dev/resources.md:110-127`; `wiki/src/rage.md`, `class-berserker.md`; talents tables (generated) | `talent_needs_active` in `messages/character.toml` (en "{ability:Bare}", fi "{ability:bare}"); Wild guard and Battle-scarred descriptions (en in data, fi `data/talent.toml:77-78, 1351-1352`) |
| 5 | **The gift**: `fury_hearted.toml`; `excludes` may name any talent; `source_for` for class actives | `world/character/profane_tests.rs`: `a_gift_excluding_a_held_talent_is_not_drawn`; `ability.rs` test: `rage_from_a_gift_lists_under_profane` | `abilities-menu-fire-breath`-style case for Rage under Profane | `docs/dev/profane-gifts.md`; `data/profane/README.toml` (`excludes`); `wiki/src/profane-gifts.md` (generated table, one prose line) | gift name, description, line: en in data; fi in `fi/data/profane.toml` and `fi/lexicon/talent.toml` ("Raivosydäminen") |

Order: 1 and 2 are independent, then 3, then 4, then 5 (gift holders need §5's `active` need to
pick the talents). `spec/10-combat.md:40` ("only a berserker's rage") changes in slice 4. Run
`cargo xtask lang --check --strict fi` and `cargo xtask wiki --check-links` on each.

## 9. Questions for the owner

**Q1. Can you end a rage at will?**

- **A (recommended): no.** It ends when the fire burns out: about 12 base turns of quiet, or
  sooner by Unstoppable's spending. Rage is a commitment. Its refusals are a cost exactly because
  you cannot calm down for one potion and rage again after. An involuntary rage you could
  dismiss next turn would be a nuisance, not a danger.
- B: yes, as in D&D. `use:rage` while raging ends it for a wait's time, and Exhausted follows as
  usual. One more arm in `World::rage`, one line.

**Q2. Is a thrown flask "throw is fine" or "use consumables"?**

- **A (recommended): a throw.** It goes through the throw path (`world/health/flask.rs:5-9`), and
  a berserker hurling a firepot is in character. Nothing to build.
- B: a consumable. Throwing a potion is refused while raging; the throw stays allowed for
  weapons. A check in `World::throw_flask`, with its own message.
