# Spell components: words, gestures, and materials

Design document (2026-12-04) for #2783, **not yet approved**. Written against `origin/main` at
6cf7f0042 (version 0.26.0). Nothing here is implemented; §12 cuts it into PRs. Every number
below is data (never a code constant) and hidden in the game; the wiki states it exactly.

**The aim.** Casting gets hard limits that shape a character: what you wear, what you hold, and
what you carry decide which spells you can cast. A warrior in plate with sword and board can
still say a blessing, but can't throw a fireball. A wizard who wants plate pays for it on every
spell with gestures. A summoner needs a supply. These are tensions to build around, not small
bonuses.

## Contents

1. Summary
2. The owner's brief, and what exists today
3. The components in data
4. Verbal: what stops a spoken spell
5. Somatic, part 1: armour by weight
6. Somatic, part 2: a free hand
7. Material
8. The talents
9. Creatures
10. What the player sees
11. Scrolls, wands, rods, prayer, abilities; saves; the wiki and the docs
12. Build slices
13. Questions for the owner
14. Choices made along the way

## 1. Summary

| Piece | Proposal |
|---|---|
| Components | Each spell file names its components: `components = ["verbal", "somatic"]`, and a `material` table for M. Most spells are V+S; a few are V only (words: blessings, the paladin's three) or S only (a sign: Evil eye, Blink, Silence, Mesmerise, Thunderclap). §3, the full table in §3.1 |
| Verbal | Statuses refuse components, not "cast": a new status field `denies = ["verbal"]`. Silenced denies V, so S-only spells still work while silenced. Engulfed denies V, Webbed denies S. Raging still refuses every spell. §4 |
| Somatic: armour | `spell_cost_percent` per object is replaced by a **hindrance** computed from the **weight** of worn armour: `(weight − allowance) × percent per kg` (in data). It feeds the two things that exist today, the **mana cost** and the **miscast difficulty**, and **only for S spells**. No third axis. Mithril armour hinders half as much as steel because it weighs half as much. Battle caster and Mage-wrought ease it as today. §5 |
| Somatic: free hand | An S spell needs **one free hand**: an empty hand slot, or one holding a thing marked `spell_hand = true`: every **staff**, and the **buckler**. No free hand: the spell is **refused** (no time, no mana), shown greyed out in the menu with the reason. Two shields' 75 % fumble is retired: the free-hand rule replaces it. §6 |
| Material | `material = { gem = 300 }` (a gem worth at least 300 gold, the least worthy one that qualifies is used up), `{ herbs = 2 }` (any two herbs), and the existing corpse spells shown as M. On the summons and the top spells: Call of the wild, Call of the forest, Cloudburst (herbs); Call the elements, Chain lightning, Sunfire (gems); Rouse the dead, Grave feast, Charnel burst (corpse, as today). Spent only once the cast is sure to go off. §7 |
| Talents | Two, as the owner asked. **Spell in hand** (weaponcraft tree, choose a weapon skill, needs rank 4 in it): a held weapon of that skill counts as a free hand. **Shield-hand signs** (guard tree, needs rank 4 in Sword and Board, Two Shields, or Battle caster): a held shield counts as a free hand. §8 |
| Creatures | Obey V and S exactly as the player does (the same functions on `Actor`); their AI never picks a spell it can't cast now. They need no material. §9 |
| UI | The abilities menu shows each spell's components as a short tag (V, S, M; letters from the language files) and greys out a spell it can't cast now, with the reason ("your hands are full", "you carry no gem fine enough"). The spell's info names the material and how many casts you carry. §10 |
| Untouched | Scrolls, wands, rods, prayer, and non-spell abilities have no components. Burden still slows casting. §11 |
| Slices | Six PRs, test-first: V and the data field; armour by weight; the free hand; materials; the talents; creature content review. §12 |

## 2. The owner's brief, and what exists today

The owner (#2783): spells have verbal, somatic, and, for stronger spells such as summons,
material components; most spells have V and S. Somatic failure and/or cost rises with the weight
of worn armour. Somatic needs one free hand; a wielded staff counts as one. Talents may let other
weapon types count as a free hand, gated by weapon or armour skill. Gems could be a material.

What exists, and what this design builds on:

- **Armour and casting.** Eight objects carry `spell_cost_percent` (chain mail 10, scale 20,
  banded 30, plate 40, full plate 50, great helm 10, large shield 10, tower shield 20). Their sum,
  less each piece's Mage-wrought `spell_ease` (`Actor::worn_spell_cost`), less Battle caster's
  `armour` ease of 5 to 50 % (`Actor::armour_spell_cost`, `world/magic/cast.rs`), raises a
  spell's mana (`SpellRules::mana`) and its miscast difficulty by 1 per 10 % (`miscast.toml`
  `armour_percent`; `miscast.rs`). Above 0, a spell that rolls to hit is cast in the armoured grip,
  the Battle caster style (`cast_style.rs::spell_grip`). Burden makes casting slower
  (`schedule.rs::cast_price`).
- **Failure.** A miscast is a Spellcraft check *after* the spell goes off; failing rolls the
  miscast table, it never cancels the spell. The one percent failure that cancels a spell is two
  shields' (`two_shields.rs`, 75 %, eased by the Two Shields style's `ease_spell`).
- **Silence.** Status `blocks` lists action ids; Silenced and Raging block `cast` (Silenced also
  `read`, `song`, `throw_voice`). The Silence spell lays Silenced. Swīge, a unique, hushes all
  casting around its wearer (`hush.rs`). There is no gag.
- **Hands.** Slots with `hand = true`: main, off, and the profane gifts' third hand and tail.
  `Actor::grip` names how the hands are held. Staves (quarterstaff, ironwood staff) are
  two-handed weapons of the `staves` skill; nothing about them helps casting. No free-hand rule
  exists.
- **Materials.** No spell consumes an item, but three spells consume or need a corpse. Gems are
  worth only gold (size × cut × kind; Jewelcraft's Cut raises a gem's cut); herbs feed Alchemy;
  crystals give mana and feed Enchanting.
- **Talents.** `needs` already supports `weapon_skills`, `chosen` (rank in the chosen skill),
  and `any_weapon_skill = { of = [...], rank = N }`. There is no armour skill; the nearest things
  are the Battle caster style (casting in armour) and the shield styles.
- **Who casts with what today** (class kits and class spells): wizard (quarterstaff), druid
  (quarterstaff and sling), witch and bard (dagger), ranger (short sword), priest (mace and
  buckler), paladin (long sword and small shield).

## 3. The components in data

Every spell file gains a required `components` list, of `"verbal"`, `"somatic"`, or both (at
least one; the loader refuses an empty list, an unknown word, or a repeat). Material is a
separate optional table (§7), because it carries its own values. A spell with a `corpse` field
is shown as M without a `material` table: the corpse is its material, and the existing rule
stays the one home of how it is used.

Required rather than defaulted: a new spell's author decides, and a missing field is a load
error, not a silent V+S.

### 3.1 Every spell's components

V+S unless listed here. The reasons are in the spells' own words.

| Components | Spells |
|---|---|
| **V only** (words, a prayer) | Blessing, Benison, Unbinding, Brand, Fear |
| **S only** (a sign, a look) | Evil eye, Mesmerise, Blink, Thunderclap, Silence |
| **V, S, M: herbs** | Call of the wild (1), Cloudburst (2), Call of the forest (3) |
| **V, S, M: a gem** | Chain lightning (worth 100), Call the elements (300), Sunfire (500) |
| **V, S, M: a corpse** (as today) | Grave feast, Charnel burst, Rouse the dead |

Why these:

- **V only.** The paladin's three spells (Blessing, Brand, Unbinding) and the priest's spoken
  blessings (Benison, "a blessing spoken"). The armoured holy warrior's magic is words: armour
  doesn't hinder it and a sword and shield don't stop it. That keeps the paladin's kit whole and
  gives "armour caster" a real identity: a small, chosen set of spells, not every spell at a
  discount. Fear is a word of dread.
- **S only.** The silent spells: the counter to being silenced. Blink is the escape a silenced
  caster still has; Silence can't be a spoken spell; Evil eye and Mesmerise are a look and a
  sign; Thunderclap is a clap of the hands.
- **M.** The summons and the three strongest damage and weather spells. Each caster's
  supply matches the class: the druid gathers herbs (they start with Herbalism), the wizard
  buys or finds gems, the witch already uses corpses.

## 4. Verbal: what stops a spoken spell

A **verbal** component needs a voice. Statuses decide when there is none.

- **Data.** A new status field `denies = ["verbal" | "somatic"]`: the components refused while
  it lasts. A spell needing a denied component is refused (no time, no mana), as `blocks`
  refuses an action today. `blocks = ["cast"]` stays: it still refuses every spell (Raging).
- **Silenced:** `blocks = ["read", "song", "throw_voice"]`, `denies = ["verbal"]`. A silenced
  caster can still cast S-only spells. The Silence spell's description changes to say spoken
  spells.
- **Engulfed:** adds `denies = ["verbal"]` (a mass over your mouth). **Swallowed:** adds
  `blocks = ["cast"]` (nothing in a maw is free). **Webbed:** adds `denies = ["somatic"]`
  (strands bind the arms; a hard counter that spiders now pose to casters).
- **Raging** keeps `blocks = ["cast"]`: a berserker is too wild for any spell.
- **Deep water:** no change. Swimming is at the surface; nothing stops the voice there.
- **Swīge** stays as it is (a unique: it follows no rules). Its hush still stops every spell.
- **No gag** is added now. `denies` is what a future gag would use; nothing in the game gags
  today, and the owner's rules add no mechanic without a source.

One thing changes as a side effect: `blocks = ["cast"]` also refuses abilities paid in mana. A
Silenced player who had a non-spell ability paid in mana could not use it before, and can after.
Slice 1 lists such abilities (if any) and says what each does.

## 5. Somatic, part 1: armour by weight

**What it is.** One number, the caster's **hindrance** (a percent), from the weight of the
armour they wear. It works through the two things that exist: the **mana cost** (`SpellRules::
mana`, as `spell_cost_percent` does now) and the **miscast difficulty** (+1 per `armour_percent`
10 %, as now). The change: **only spells with a somatic component** pay it. A V-only spell is
cast in plate as if in a robe.

**No new failure chance.** The miscast check is already the failure axis: it scales with
Spellcraft and the spell's level, and with this design it bites harder in heavy armour because the
hindrance grows with weight. A second, cancelling failure roll would be a third axis on the same
tension. (The owner may prefer one: question 1.)

**The formula** (a new `[somatic]` table in `assets/data/spells.toml`, beside the cost table it
feeds):

```toml
[somatic]
kinds = ["body", "helmet", "gloves", "boots", "shield"]  # object kinds that are armour
allowance = 6000      # grams of armour worn that hinder nothing
per_kg = 25           # tenths of a percent per kilogram above it (2.5 %)
```

hindrance = max(0, (Σ grams of worn pieces of those kinds − allowance) × per_kg ÷ 10000) %, rounded down,
then each piece's Mage-wrought `spell_ease` off the sum, then Battle caster's ease, as today.

The weight is the item's real weight, so its **material** counts: a mithril piece (weight 50 %)
hinders half as much as steel. That is a reason to want mithril that no number had to add.

**Calibration** with the numbers above (today's value in brackets):

| Worn | Weight | Hindrance |
|---|---|---|
| Leather jerkin | 3.5 kg | 0 (0) |
| Studded leather and iron helm | 8 kg | 5 (0) |
| Chain mail | 11 kg | 12 (10) |
| Scale mail | 14 kg | 20 (20) |
| Plate armour | 22 kg | 40 (40) |
| Full plate, great helm, gauntlets, iron-shod boots | 31 kg | 62 (60) |
| Mithril full plate alone | 12.5 kg | 16 (50) |

The heavy end stays where it is; the middle now counts helmets, gauntlets, and boots, which were
free; light armour stays free. Shields count by weight like the rest (a small shield 2.5 kg), but
the free-hand rule (§6) is what really stops a shield-bearer's gestures.

**What retires:** the `spell_cost_percent` field on the eight objects and in
`objects/README.toml`; `Actor::worn_spell_cost` reads the weights instead. The Battle caster grip
(`spell_grip`) applies when the spell is S and the hindrance is above 0. Burden's slower casting
is untouched: that is all carried weight and time, this is worn armour and cost.

## 6. Somatic, part 2: a free hand

An S spell needs **one free hand** at the moment it is cast.

- **A free hand** is a slot with `hand = true` and `signs = true` (new slot field: the main, off,
  and third hands; not the tail) that is empty, or that holds a thing whose object says
  `spell_hand = true`.
- **`spell_hand = true`** goes on **every staff** (the quarterstaff, the ironwood staff; the loader
  refuses an object of the `staves` skill without it, so a new staff can't forget) and on the
  **buckler** (strapped to the forearm, the hand is open). A unique may set it on anything.
- **A two-handed weapon** fills both hands: no free hand, unless it is a staff. A grown third
  hand left empty is free.
- **Weapon and shield, two weapons, two shields:** no free hand (a buckler excepted).
- **One one-handed weapon and nothing else:** the off hand is free.
- **The missile weapon slot and the tool slot** are not hands. A bow ready doesn't stop a spell.
- **No free hand: the spell is refused**, no time and no mana, as Silenced refuses one. A
  requirement the owner stated as "needs" is a hard limit, and a refusal is clearer than a chance
  ("your hands are full"). The player can see it coming and act: put the shield away (one `wield`
  action), or cast a V-only spell.
- **Two shields' spell failure retires.** Two shields leave no free hand, so their S spells are
  refused; their V-only spells now go off. The `spell_failure` bane and the Two Shields style's
  `ease_spell` leave `[two_shields]` in `weapon_skills.toml`, and `World::shields_fumble` goes.
  Shield-hand signs (§8) is the new way for a shield fighter to gesture.

**Class kits still work:** the wizard, druid (staff), witch, bard (dagger, off hand free), ranger
(short sword), priest (mace and buckler), and paladin (sword and shield, V-only spells) each cast
every spell they start with. A test in slice 3 states this for every class.

## 7. Material

**The data:** an optional table on a spell, one of:

- `material = { gem = 300 }`: a loose gem worth at least 300 gold (its kind × size × cut, the
  rule `gems.toml` already prices with). The **least worthy** gem that qualifies is used up, so a
  flawless diamond is never spent where a garnet would do. No prompt: the rule is fixed and
  stated.
- `material = { herbs = 2 }`: any two herbs (`herbs.toml`), the most plentiful
  stacks first.
- A spell with a `corpse` field is M already, used as today (`kept` or `consumed`).

**Consumed, not a focus.** A focus is a gate passed once and then forgotten; a consumed material
is a cost on every cast that keeps supply in play. It is spent with the mana, only once the cast
is sure to go off. Only a cast paid in the caster's own mana asks for it (§11).

**Supply, so no caster is locked out** (the softlock rule: only a world-made trap is a bug):
gems are found in loot and purses at every depth, sold by general shops and Gimmwīc's gem dealer,
and Jewelcraft's Cut raises a cheap gem's worth past a threshold. Herbs are gathered in the
dungeons (glowing fungus) and foraged in the wild, renewably, by Herbalism, which every druid
starts with, and sold by alchemists. Corpses are everywhere. No quest or victory asks for an M
spell; every caster's lower spells need nothing.

**Crystals are not materials.** They are the mana and enchanting resource; making them a third
thing blurs both. Gems are loot with no use today, so they gain one.

## 8. The talents

Two talents, as the owner asked (#2783). Neither is a class talent; both are picked.

| Talent | Tree | Needs | Effect |
|---|---|---|---|
| **Spell in hand** | weaponcraft | a choice of weapon skill (`choice = "weapon_skill"`), `chosen = 4` | A held weapon of the chosen skill counts as a free hand. Taken again for another skill (each pick its own, as Weapon focus). |
| **Shield-hand signs** | guard | `any_weapon_skill = { of = ["sword_and_board", "two_shields", "battle_caster"], rank = 4 }` | A held shield counts as a free hand. |

A new effect kind each (`spell_hand_weapon { skill }` from the choice, `spell_hand_shield`), read by
the free-hand rule only. "Weapon skill or armour skill": the weapon skill is the chosen weapon's;
there is no armour skill, so the casting-in-armour style (Battle caster) and the shield styles
stand for it (question 2). Rank 4 is in data, in the talent files.

**With Battle caster:** Battle caster eases the armour's **hindrance** (§5), as now; these talents
lift the **hand** limit. A battle mage in plate with sword and board needs both: Shield-hand signs
(or Spell in hand for the sword) to gesture at all, and Battle caster ranks to make the gesture
cheap. Battle caster rank 4 is one of the gates for Shield-hand signs, so the style leads into it.

No other talent is added (the house rule: none unless the owner asks). A silent-casting or
still-casting talent would be the obvious next one; it is not proposed.

## 9. Creatures

Creatures obey **V and S** exactly as the player does: the same `Actor` functions read their
statuses, worn armour, and hands. A Silenced creature can still cast its S-only spells; a webbed
one its V-only spells; a duergar priest with mace and shield can't gesture. `creature_spell`
skips a spell it can't cast now, as it skips one it lacks the mana for, so a caster that can't
cast fights on.

**No material** for creatures: they carry no gem pouches, and their calls are their own. Their
corpse spells keep the corpse rule as today.

**Content review** (slice 6): every `combat = "caster"` type whose gear or kit leaves it no free
hand, or whose armour hinders it beyond its spells' reach, is listed in the PR, and each is fixed
in its data (a buckler, a staff, a V-only list, or left so on purpose and said why).

## 10. What the player sees

- **The abilities menu** (`a`, the spell rows): after the name, a dim tag of the components,
  `V S M` in the order they apply ("VS", "S", "VSM"), the letters from `assets/lang/` (Finnish
  gets its own: S for sanat, E for ele, A for aine, or as the translator decides). A spell that
  can't be cast now is greyed out as an unavailable ability is today, and choosing it says why:
  - a denying status: the status's own line, as `Unavailable::While` says it today;
  - `Unavailable::NoFreeHand`: "Your hands are full: this spell needs a free hand.";
  - `Unavailable::NoMaterial`: "You carry no gem fine enough." / "You carry too few herbs.".
- **The spell's info page** says the components in words ("Spoken and gestured, and a gem worth
  at least 300 gold, used up"), and how many casts the pack holds the material for (a count the
  player can see by looking at their pack). With an S spell and a hindrance above 0: "Your armour
  hinders its gestures." No number: the mana cost already shows the cost side, the miscast risk
  stays hidden.
- **Messages:** on an M cast, "The garnet crumbles to dust." (the gem named as the player knows
  it); refused casts take no time and say the reason above.
- **Perception:** components and the materials' values are spell and item data the player sees;
  their own hands, statuses, and pack are their own. A creature's components are not shown in the
  game (it would tell the player its spell list); the wiki's creature tables may.
- **Text snapshots** in `screen_snapshots.rs`: the spell rows with tags, a greyed row with each
  reason, the info page.

## 11. Scrolls, wands, rods, prayer, abilities; saves; the wiki and the docs

- **Scrolls, wands, rods:** no components; their magic is the item's (the miscast design's rule
  already exempts them). A scroll is still read aloud: Silenced's `blocks = ["read"]` stays.
- **Prayer, class actives, weapon abilities:** not spells; no components.
- **Saves:** pinned to the version; no shim. Nothing new is saved: components are data, hands and
  statuses are already saved. Replays that cast an S spell in armour or with full hands change
  outcome; slice PRs re-create the affected ones and say so.
- **Content migration:** `components` on all 72 spells (slice 1); `spell_cost_percent` off eight
  objects (slice 2); `spell_hand` on three objects and `signs` on three slots (slice 3); the
  `[two_shields]` spell fields removed (slice 3); `material` on six spells (slice 4).
- **The wiki** (the exact numbers): `spellcasting.md` gains **Components** (what V, S, M mean,
  what stops each, the free-hand rule, the hindrance formula); a generated table of every spell's
  components and material (`xtask/src/wiki/`, its own page or beside the spell list, at most five
  columns); a generated table of each armour piece's weight and hindrance alone, and the
  calibration examples; `miscasts.md` (the difficulty's armour term), `fighting-styles.md` (two
  shields, Battle caster), `gems.md` and `herbs.md` (what spells use them), `status-list.md`
  (generated: what each status denies), the class pages of the casting classes, the talents'
  generated tables, and `TERMS.md` (components, free hand, hindrance).
- **The docs:** `docs/dev/spells.md` (components, the material rule), `caster-styles.md` (the
  armoured grip only for S), `equipment.md` (`spell_hand`, `signs`), `mana.md` (the cost's armour
  term), `docs/dev/status-effects.md` (`denies`), and the spec's magic section. `magic.md` and
  `miscasts-review.md` stay as history.
- **Language:** every new line in English and Finnish in the same PR.

## 12. Build slices

Small PRs, each test-first (a failing test named in the PR before the code). 1 comes first; 2, 3,
and 4 depend only on 1 and may run in parallel; 5 after 3; 6 after 3.

1. **Components and V.** The `components` field (required) on all 72 spells per §3.1; the
   status field `denies`; Silenced, Engulfed, Swallowed, Webbed per §4; the refusal for the player
   and the creature AI; the menu tag and the denied-status reason; the wiki's components table and
   status list. Red first: "a Silenced player casts Blink" and "a Silenced player is refused
   Spark" fail today the first way.
2. **Armour by weight.** `[somatic]` in `spells.toml`; `worn_spell_cost` from weights;
   `spell_cost_percent` retired; the hindrance only on S spells (cost, miscast, grip); the
   generated hindrance table. Red first: "Blessing costs the same in full plate as unarmoured";
   "mithril plate hinders half of steel plate".
3. **The free hand.** `signs` on slots, `spell_hand` on objects (staves checked by the loader);
   `Unavailable::NoFreeHand`; the AI filter; two shields' spell failure retired; the class-kit
   test (every class casts its starting spells in its kit). Red first: "sword and shield refuse
   Spark", "a quarterstaff casts Spark".
4. **Materials.** The `material` table (gem worth, herbs); the least-worthy and most-plentiful
   picks; spent with the mana; `Unavailable::NoMaterial`; the info page's count; creatures
   exempt; the wiki's gem and herb pages. Red first: "Sunfire without a gem is refused", "the
   cheaper of two qualifying gems is used up".
5. **The two talents** (§8), their effect kinds, the talent tables. Red first: "a long sword at
   rank 4 with Spell in hand for long blades casts Spark beside a shield".
6. **Creature review** (§9): the list of casters affected and each one's data fix, with a dump
   of each changed caster casting.

## 13. Questions for the owner

1. **Armour: cost and miscast only, or also a fizzle?** Proposed: the hindrance raises mana cost
   and miscast difficulty (as today, but only for S spells and by weight). Do you also want a
   chance that the spell fails outright (mana and time spent), as two shields have now?
2. **"Armour skill":** there is no armour skill. Proposed: Battle caster (casting in armour) and
   the shield styles (Sword and Board, Two Shields) stand for it in Shield-hand signs' gate. Or
   should there be a real armour skill?
3. **The buckler as a free hand:** proposed, so the priest's mace and buckler still casts. Or
   should the priest give up the buckler (or change kit)?
4. **The paladin's spells V only** (Blessing, Brand, Unbinding): proposed, so a paladin in plate
   with sword and shield casts them freely. Or should paladins too face the hand and armour rule?
5. **Gems by worth** (at least N gold, the least worthy used), proposed; or by size (at least a
   medium gem)?

## 14. Choices made along the way

- **A hindrance from weight replaces per-item percents**, rather than adding a weight term beside
  them: one home for the number, and the owner asked for weight.
- **Refused, not penalised, without a free hand:** the owner's "needs"; and a percent penalty
  there would duplicate the armour axis.
- **All staves are spell hands**, not a caster kind of staff: the owner said "a wielded staff";
  the loader makes every staff carry the flag.
- **The tail is no spell hand:** it holds a light weapon, it makes no signs.
- **Swīge unchanged:** uniques follow no rules.
- **No gag, no still or silent casting talent:** nothing in the game would use them yet.
- **Creatures pay no material:** a gem economy for monsters adds bookkeeping and no play.
- **Crystals stay out of materials:** they already have two jobs.
