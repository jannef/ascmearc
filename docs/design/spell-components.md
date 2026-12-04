# Spell components: words, gestures, and materials

Design document (2026-12-04) for #2783, **not yet approved**. Written against `origin/main` at
07182172d (version 0.26.0). The owner answered the first round of questions on 2026-12-04; the
answers are written in as decided (§2.1). Nothing here is implemented; §14 cuts it into PRs.
Every number below is data (never a code constant) and hidden in the game; the wiki states it
exactly.

**The aim.** Casting gets hard limits that shape a character: what you wear, what you hold, and
what you carry decide which spells you can cast. A warrior in plate with sword and board can
still say a blessing, but can't throw a fireball. A wizard who wants plate pays for it on every
spell with gestures, and learns to wear it. A summoner needs a supply. These are tensions to
build around, not small bonuses.

## Contents

1. Summary
2. The owner's brief, and what exists today
3. The components in data
4. Verbal: what stops a spoken spell
5. Somatic, part 1: armour by weight
6. Fizzles: the miscast table
7. Armour skills
8. Somatic, part 2: a free hand
9. Material, and what a gem is worth
10. The talents
11. Creatures
12. What the player sees
13. Scrolls, wands, rods, prayer, abilities; saves; the wiki and the docs
14. Build slices
15. Questions for the owner
16. Choices made along the way

## 1. Summary

| Piece | Design |
|---|---|
| Components | Each spell file names its components: `components = ["verbal", "somatic"]`, and a `material` table for M. Most spells are V+S; a few are V only (words: the blessings and the paladin's three) or S only (a sign: Evil eye, Blink, Silence, Mesmerise, Thunderclap). §3, the full table in §3.1 |
| Verbal | Statuses refuse components, not "cast": a new status field `denies = ["verbal"]`. Silenced denies V, so S-only spells still work while silenced. Engulfed denies V, Webbed denies S. Raging still refuses every spell. §4 |
| Somatic: armour | `spell_cost_percent` per object is replaced by a **hindrance** from the **weight of every piece of armour worn**, light armour and shields too, with no free allowance: **2 % per kg**. It raises the **mana cost** and the **miscast difficulty**, and **only for S spells**. No failure roll of its own. Mithril hinders half as much as steel. The heavy end lands where it is today (full plate 50, as now). §5 |
| Fizzles | The miscast table gains three **fizzles** just above the boons (totals 17 to 22): the spell does not go off; the mana and the time are spent. Armour, by raising the miscast difficulty, makes them likelier. §6 |
| Armour skills | Two new trained skills, **Light armour** and **Heavy armour**, ranks 0 to 10 like the weapon skills, trained by blows aimed at you and by S spells cast in the armour. Each eases its armour's hindrance, raises its Dexterity cap, and in time its Protection. They replace Armour training and Heavy armour mastery; Armour drill becomes a rank raise; Battle caster keeps its aim and its ward but gives its armour ease to the skills. §7 |
| Somatic: free hand | An S spell needs **one free hand**: an empty hand slot, or one holding a **staff** (`spell_hand = true`). A **buckler is not a free hand.** No free hand: the spell is **refused** (no time, no mana), shown greyed out with the reason. Two shields' 75 % fumble is retired. The priest's buckler moves into the pack. §8 |
| Material | `material = { gem = 300 }` (the least valuable loose gem worth at least 300 gold is used up), `{ herbs = 2 }` (any two herbs), and the existing corpse spells shown as M. Spent only when the spell goes off (a fizzle keeps it). A Cut that raises a gem's cut now keeps its size, so cutting always pays when it succeeds. §9 |
| Talents | Two, as the owner asked. **Spell in hand** (a weapon of the chosen skill at rank 4 counts as a free hand). **Shield-hand signs** (rank 4 in an armour skill: a held shield of that skill's class counts). §10 |
| Creatures | Obey V and S exactly as the player does; their AI never picks a spell it can't cast now. They need no material. §11 |
| UI | The abilities menu shows each spell's components as a short tag and greys out a spell it can't cast now, with the reason. The armour skills are listed with the weapon skills (`W`). §12 |
| Untouched | Scrolls, wands, rods, prayer, and non-spell abilities have no components. Burden still slows casting. §13 |
| Slices | Ten PRs, test-first. §14 |

## 2. The owner's brief, and what exists today

The owner (#2783): spells have verbal, somatic, and, for stronger spells such as summons,
material components; most spells have V and S. Somatic failure and/or cost rises with the weight
of worn armour. Somatic needs one free hand; a wielded staff counts as one. Talents may let other
weapon types count as a free hand, gated by weapon or armour skill. Gems could be a material.

### 2.1 The owner's answers (2026-12-04)

1. **All armour counts by its weight**, light armour too, and bucklers too; no free allowance.
   **A buckler is not a free hand.** (§5, §8)
2. **Armour raises mana cost and miscast difficulty only**, no outright failure roll of its
   own. **Fizzles go into the miscast table** as low-severity outcomes. (§5, §6)
3. **Armour skills** are added (light, medium, and heavy, or light and heavy: the design picks
   two, §7). They ease the armour's casting hindrance and carry what today's armour-training
   talents give. Shield-hand signs is gated by them. (§7, §10)
4. **The paladin's spells are V only.** (§3.1)
5. **Gem materials by base value in gold**, and cutting a gem must raise its value. (§9)

### 2.2 What exists

- **Armour and casting.** Eight objects carry `spell_cost_percent` (chain mail 10, scale 20,
  banded 30, plate 40, full plate 50, great helm 10, large shield 10, tower shield 20). Their sum,
  less each piece's Mage-wrought `spell_ease` (`Actor::worn_spell_cost`), less Battle caster's
  `armour` ease of 5 to 50 % (`Actor::armour_spell_cost`, `world/magic/cast.rs`), raises a
  spell's mana (`spells.toml`: × (100 + percent) %) and its miscast difficulty by 1 per 10 %
  (`miscast.toml` `armour_percent`; `miscast.rs`). Above 0, every spell is cast in the armoured
  grip, the Battle caster style (`cast_style.rs::spell_grip`). Burden makes casting slower
  (`schedule.rs::cast_price`).
- **Armour training.** Three talents train armour: **Armour training** (guard tree, Dexterity
  cap +2), **Heavy armour mastery** (guard, needs Armour training: Protection +1 in body armour
  of Protection 3 or more), and **Armour drill** (the warrior's grant at level 25: Dexterity cap
  +1, Protection +1 in any body armour). **Stalwart** (guard) needs Armour training. **Mage
  armour** (the wizard's, Deflection +2 in no body armour) and the shield talents (Shield line,
  Shield expert, Shield wall) are about shields and wards, not wearing armour. No skill trains
  armour.
- **Failure.** A miscast is a Spellcraft check *after* the spell goes off; failing rolls the
  miscast table (`miscasts/`, ranges tiling totals 1 and up, higher worse; boons 1 to 16, the
  `fizz` row 17 to 18 loses 10 % of the mana left; `safe_below = 71`). It never cancels the
  spell. The one failure that cancels a spell is two shields' (`two_shields.rs`, 75 %, eased by
  the Two Shields style's `ease_spell`).
- **Silence.** Status `blocks` lists action ids; Silenced and Raging block `cast` (Silenced also
  `read`, `song`, `throw_voice`). Swīge, a unique, hushes all casting around its wearer
  (`hush.rs`). There is no gag.
- **Hands.** Slots with `hand = true`: main, off, and the profane gifts' third hand and tail.
  Staves (quarterstaff, ironwood staff) are two-handed weapons of the `staves` skill; nothing
  about them helps casting. No free-hand rule exists.
- **Gems.** Worth `value` (the gem's, 30 to 400 gold) × size % (tiny 30, small 100, medium 400,
  large 1500, huge 5000) × cut % (uncut 25, crude 60, fair 100, fine 160, exquisite 250,
  flawless 400) (`gems.toml`). Jewelcraft's Cut (`world/crafting/cut.rs`) sets the cut by the
  check's margin, a grade every 5 (`cut_step`). Its outcome rule: a first cut keeps the size
  unless it reaches only crude; **a re-cut always loses a size**. §9.2 shows what that does to
  the value.
- **Who casts with what today** (class kits and class spells): wizard (quarterstaff), druid
  (quarterstaff and sling), witch (dagger), bard (short sword or scimitar), ranger (short sword,
  leather jerkin and boots), priest (mace and buckler), paladin (long sword and small shield,
  hardened leather jerkin, iron helm, gauntlets).

## 3. The components in data

Every spell file gains a required `components` list, of `"verbal"`, `"somatic"`, or both (at
least one; the loader refuses an empty list, an unknown word, or a repeat). Material is a
separate optional table (§9), because it carries its own values. A spell with a `corpse` field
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

- **V only** (decided, the owner's answer 4). The paladin's three spells (Blessing, Brand,
  Unbinding) and the priest's spoken blessing (Benison, "a blessing spoken"). The armoured holy
  warrior's magic is words: armour doesn't hinder it and a sword and shield don't stop it. That
  keeps the paladin's kit whole and gives "armour caster" a real identity: a small, chosen set
  of spells, not every spell at a discount. Fear is a word of dread.
- **S only.** The silent spells: the counter to being silenced. Blink is the escape a silenced
  caster still has; Silence can't be a spoken spell; Evil eye and Mesmerise are a look and a
  sign; Thunderclap is a clap of the hands.
- **M.** The summons and the three strongest damage and weather spells. Each caster's
  supply matches the class: the druid gathers herbs (they start with Herbalism), the wizard
  buys, finds, or cuts gems, the witch already uses corpses.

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

**What it is.** One number, the caster's **hindrance** (a percent), from the weight of every
piece of armour they wear: body armour, helmets, gloves, boots, and shields, the light ones
too (the owner's answer 1). Clothing and cloaks are not armour and weigh nothing here. It works
through the two levers that exist: the **mana cost** (× (100 + hindrance) %, where
`spell_cost_percent` sits now) and the **miscast difficulty** (+1 per `armour_percent` 10 %, as
now). The change: **only spells with a somatic component** pay it. A V-only spell is cast in
plate as if in a robe.

**No failure roll of its own** (the owner's answer 2). The miscast check is the failure axis:
the hindrance raises its difficulty, so a caster in heavy armour miscasts more often, and the
miscast table's low rows are now fizzles (§6). That is how armour makes a gesture fail.

**The formula** (a new `[somatic]` table in `assets/data/spells.toml`, beside the cost table it
feeds):

```toml
[somatic]
classes = ["body_armour", "helmets", "gloves", "boots", "shields"]  # item classes that are armour
per_kg = 20     # tenths of a percent per kilogram worn (2 %)
grip_at = 10    # the hindrance (before any ease) from which spells are cast in the armoured grip
```

For each worn piece of those classes: its share is `grams × per_kg ÷ 1000` tenths of a percent;
its Mage-wrought `spell_ease` comes off its own share (never below 0); its armour skill's ease
(§7) takes its percent off. The shares are summed and rounded down once, to whole percent.

The weight is the item's real weight, so its **material** counts: a mithril piece (weight 50 %
of steel) hinders half as much; a hardened-leather jerkin (45 % against leather's 35 %) a little
more than a plain one. That is a reason to want mithril that no number had to add.

**Every piece alone** (before any ease; today's `spell_cost_percent` in brackets):

| Piece | Weight | Hindrance |
|---|---|---|
| Leather gloves | 0.25 kg | 0.5 (0) |
| Leather cap | 0.6 kg | 1.2 (0) |
| Leather boots, gauntlets | 1 kg | 2 (0) |
| **Buckler**, iron helm | 1.5 kg | 3 (0) |
| Iron-shod boots | 2 kg | 4 (0) |
| Small shield | 2.5 kg | 5 (0) |
| Great helm | 3 kg | 6 (10) |
| Leather jerkin | 3.5 kg | 7 (0) |
| Padded coat | 4 kg | 8 (0) |
| Large shield | 6 kg | 12 (10) |
| Studded leather | 6.5 kg | 13 (0) |
| Chain mail | 11 kg | 22 (10) |
| Tower shield | 12 kg | 24 (20) |
| Scale mail | 14 kg | 28 (20) |
| Banded mail | 17 kg | 34 (30) |
| Plate armour | 22 kg | 44 (40) |
| Full plate | 25 kg | 50 (50) |

**Whole sets** (before any ease):

| Worn | Weight | Hindrance |
|---|---|---|
| The ranger's kit: leather jerkin, leather boots | 4.5 kg | 9 (0) |
| The paladin's kit: hardened jerkin, iron helm, gauntlets, small shield | 9.5 kg | 19 (0) |
| Full plate, great helm, gauntlets, iron-shod boots | 31 kg | 62 (60) |
| The same and a tower shield | 43 kg | 86 (80) |
| Mithril full plate alone | 12.5 kg | 25 (50) |

**Calibration.** 2 % per kg puts full plate at exactly today's 50 and a full heavy harness
within a few points of today's 60 and 80; plate armour and banded mail rise 4. With no
allowance, light armour and the middle pay where they paid nothing: a leather-clad ranger 9 %,
chain mail more than double its old 10 (22). That is the owner's rule ("light armour too");
the Light armour skill (§7) is how a caster in leathers wins it back, to nothing at rank 10.

**The armoured grip.** Today any hindering piece puts every spell in Battle caster's grip. With
every piece hindering, that would take a leather-clad caster out of Sniper and Toucher, so the
grip now starts at `grip_at` (10 %, about 5 kg: studded leather, or a jerkin and iron helm, or
a large shield), read before any ease: it is the armour you stand in, not how well you wear it.
Every spell cast at or above it, V or S, is cast in the armoured grip, so a paladin's V-only
spells still train Battle caster.

**What retires:** the `spell_cost_percent` field on the eight objects and in
`objects/README.toml`; `Actor::worn_spell_cost` reads the weights instead. Burden's slower
casting is untouched: that is all carried weight and time, this is worn armour and cost.

## 6. Fizzles: the miscast table

The owner's answer 2: a fizzle is a low-severity miscast. **The spell does not go off; the mana
and the time are spent.** Fizzles come from every miscast, so they come from casting beyond
your Spellcraft as well as from armour; armour makes them likelier by raising the difficulty.

**The check moves before the effect.** Today the check is made once the spell has gone off. Now
it is made when the cast is paid; its entry is then applied:

- a **fizzle** entry: the spell's effect never happens, its material is not spent (§9), and the
  entry's own effect follows;
- any other entry: the spell goes off in full, then the entry's effect, exactly as today.

The draws are keyed by name (`miscast/check/{key}`, `miscast/total/{key}`), so rolling them
earlier moves no other stream. A miscast's echo still makes no check.

**The data.** A new entry field `fizzle = true` (default false) beside the entry's `effect`.
The loader refuses `fizzle` on an entry that reaches `safe_below`: fizzles are low-severity by
rule, and the high rows stay "the spell went off, and then the horror".

**The rows.** Three fizzles in the band just above the boons, 17 to 22:

| Total | Entry | Fizzle, and then | Message |
|---|---|---|---|
| 1–16 | the boons | (unchanged) | |
| 17–18 | `fizz` | nothing more | "The spell fizzes out." |
| 19–20 | `sputter` (new) | 10 % of the mana left is lost (the old `fizz` effect) | "The spell sputters, and a little of your power with it." |
| 21–22 | `gutter` (new) | a crack heard by those beside (`noise`, loudness 30) | "The spell gutters out with a crack." |
| 23 and up | `singe` onwards | every row from `singe` (was 19) moves up 4, unchanged | |

`safe_below` moves from 71 to 75 so that the protected half keeps exactly its rows. Moving the
harmful rows up 4 makes each a little rarer (a check missed by about one point less); the
fizzles take that share.

**Their weights.** Rows are picked by the total (`2d12 + 5 × how far the check fell short −
ward`), so a row's weight is its width at the totals a miss lands on. With no ward:

| Check missed by | Total | Chance of a fizzle | Today's `fizz` row |
|---|---|---|---|
| 1 | 7–29 | 61 in 144 (42 %) | 23 in 144 (16 %) |
| 2 | 12–34 | 51 in 144 (35 %) | 13 in 144 (9 %) |
| 3 | 17–39 | 21 in 144 (15 %) | 3 in 144 (2 %) |
| 4 or more | 22 and up | under 1 % | 0 |

So a narrow miss, the common one, fizzles about two times in five; a wide miss rarely fizzles
and goes on to the harmful rows as today. Ward (Spellcraft, a Defensive stance) pushes totals
down into the boons, as now.

## 7. Armour skills

The owner's answer 3: armour skills, which ease the casting hindrance and carry what the
armour-training talents give.

### 7.1 Two skills: Light armour and Heavy armour

**Light and heavy, not three.** The game has eight body armours, four shields, three helmets,
two gloves, and two boots. Split three ways, "medium" would hold two body armours (chain and
scale) and no shield, helmet, glove, or boot of its own, a thin skill. Two skills also keep a
career's marks in one place: a fighter who moves from studded leather to chain to plate across
the game would abandon ranks twice with three. And the tension this design builds is two-sided:
the caster in leathers and the fighter in iron. The middle is already graded by weight: chain
hinders less than plate without a skill of its own.

| Class | Light armour | Heavy armour |
|---|---|---|
| Body | padded coat, leather jerkin, studded leather | chain mail, scale mail, banded mail, plate armour, full plate |
| Shield | buckler, small shield | large shield, tower shield |
| Helmet | leather cap, iron helm | great helm |
| Gloves | leather gloves | gauntlets |
| Boots | leather boots | iron-shod boots |

**The data.** Each object of an armour class names its skill, `armour_skill = "light_armour"`
or `"heavy_armour"`; the loader refuses an armour-class object without one. A material variant
keeps its base's skill (mithril full plate is still heavy armour; its weight already makes it
lighter to cast in).

The skills are rows of `weapon_skills.toml` with a new `role = "armour"`, inserted by group
before the styles. That gives them the weapon skills' ranks 0 to 10, marks, curves, the `W`
screen (its own group, "Armour"), class and race starting ranks, and talent gates
(`weapon_skills`, `any_weapon_skill`) with no new machinery.

### 7.2 What trains them

Marks by the `[marks]` rule (`attempt`, `hit`, scaled by level against rank), on the melee
curve:

- **An attack aimed at you** (melee, missile, a thrown thing, a spell that rolls to hit):
  `attempt` marks to each armour skill of which you wear a piece, `hit` more when it hits you,
  scaled by the attacker's level. Once per attack per skill, however many pieces.
- **An S spell you cast** while a piece of the skill's class hinders it: `attempt` marks to that
  skill, scaled by the spell's level. This is the caster's way to learn to gesture in leathers.

### 7.3 What each rank gives

Three new per-rank lists, ranks 0 to 10:

| Field | Light armour | Heavy armour | What it does |
|---|---|---|---|
| `hinder` | 0, 10, 20 … 90, 100 | 0, 5, 10 … 45, 50 | percent off the hindrance of the skill's pieces (§5) |
| `max_dex` | 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3 | 0, 0, 1, 1, 1, 2, 2, 2, 2, 3, 3 | added to the Dexterity cap of each worn piece of its class that has one |
| `protection` | 0 to rank 7, then 1 | 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2 | Protection while your body armour is of its class |

Light armour can be mastered to cast freely in leathers (rank 10: no hindrance from them);
heavy armour only halves its hindrance at rank 10, as Battle caster did. At rank 10 heavy
armour gives what the three talents gave together today (Dexterity cap +3, Protection +2).

### 7.4 The talents they replace

| Talent | Today | Becomes |
|---|---|---|
| **Armour training** (guard, pickable) | Dexterity cap +2 | **Retired**: the skills' `max_dex` |
| **Heavy armour mastery** (guard, needs Armour training) | Protection +1 in body armour of Protection 3+ | **Retired**: Heavy armour's `protection` |
| **Armour drill** (the warrior's grant at 25) | Dexterity cap +1, Protection +1 in any body armour | **Kept as the warrior's grant**, its effect now a rank raise (the existing `weapon_ranks` effect): Light armour and Heavy armour raised to rank 5 if lower |
| **Stalwart** (guard, needs Armour training) | Defensive stance costs no aim | Kept; its gate becomes `any_weapon_skill = { of = ["light_armour", "heavy_armour"], rank = 2 }` |
| **Mage armour** (the wizard's) | Deflection +2 in no body armour | Kept: a ward, not armour training |
| Shield line, Shield expert, Shield wall | Shield bonuses | Kept: they are the shield styles' |

No talent is added. The guard tree loses two picks; nothing replaces them (the house rule: a
cut rule is not replaced).

**Starting ranks:** warrior Light 2, Heavy 1; paladin Light 1, Heavy 1; ranger and thief
Light 1. Every other class starts at 0. Creatures have 0 unless their data gives ranks (§11).

### 7.5 Battle caster: narrowed

Battle caster's `armour` ease (5 to 50 %) did what Heavy armour's `hinder` now does. Two eases on
one number would double-count, so **the ease moves to the armour skills** and Battle caster
keeps what is its own: the armoured grip (§5, from `grip_at`), its `to_hit` for spells that
roll to hit, and Spell guard at rank 4. The armour skills say how well you *wear* armour; Battle
caster says how well you *fight with spells* in it. A battle mage wants both. The `armour` field
leaves the style fields of `weapon_skills.toml`.

## 8. Somatic, part 2: a free hand

An S spell needs **one free hand** at the moment it is cast.

- **A free hand** is a slot with `hand = true` and `signs = true` (new slot field: the main, off,
  and third hands; not the tail) that is empty, or that holds a thing whose object says
  `spell_hand = true`.
- **`spell_hand = true`** goes on **every staff** (the quarterstaff, the ironwood staff; the loader
  refuses an object of the `staves` skill without it, so a new staff can't forget). A unique may
  set it on anything.
- **The buckler is not a free hand** (the owner's answer 1): it is a shield; a hand holding it
  holds a shield. Its 1.5 kg hinders by weight as any shield (§5).
- **A two-handed weapon** fills both hands: no free hand, unless it is a staff. A grown third
  hand left empty is free.
- **Weapon and shield (a buckler too), two weapons, two shields:** no free hand.
- **One one-handed weapon and nothing else:** the off hand is free.
- **The missile weapon slot and the tool slot** are not hands. A bow ready doesn't stop a spell.
- **No free hand: the spell is refused**, no time and no mana, as Silenced refuses one. A
  requirement the owner stated as "needs" is a hard limit, and a refusal is clearer than a chance
  ("your hands are full"). The player can see it coming and act: put the shield away (one `wield`
  action), or cast a V-only spell.
- **Two shields' spell failure retires.** Two shields leave no free hand, so their S spells are
  refused; their V-only spells now go off. The `spell_failure` bane and the Two Shields style's
  `ease_spell` leave `[two_shields]` in `weapon_skills.toml`, and `World::shields_fumble` goes.
  Shield-hand signs (§10) is the new way for a shield fighter to gesture.

**The priest's kit changes.** Mace and buckler leave no free hand, and the priest's first
spells (Mend at level 1, Cure wounds at 3) are V+S. The kit's `{ wield = "buckler" }` becomes a
plain `"buckler"`: carried in the pack, not held. The priest starts with the mace alone, the off
hand free, and chooses: wield the buckler for a fight in the front rank (Blessing and Benison,
V only, still go off), put it away to heal. No staff: the priest's skill is maces, and a staff
would hand them an untrained weapon. The kit's comment changes with it.

**Every class kit still casts its starting spells:** wizard and druid (staff), witch (dagger,
off hand free), bard (short sword or scimitar, off hand free), ranger (short sword; the bow is in
the missile slot), priest (mace, buckler in the pack), paladin (sword and shield, V-only
spells). A test in slice 6 states this for every class.

## 9. Material, and what a gem is worth

### 9.1 The material rule

**The data:** an optional table on a spell, one of:

- `material = { gem = 300 }`: a loose gem whose base value in gold (`gems.toml`'s rule: the
  gem's value × its size's × its cut's multiplier) is at least 300 (the owner's answer 5). The
  **least valuable** gem that qualifies is used up, so a flawless diamond is never spent where a
  garnet would do. No prompt: the rule is fixed and stated.
- `material = { herbs = 2 }`: any two herbs (`herbs.toml`), the most plentiful stacks first.
- A spell with a `corpse` field is M already, used as today (`kept` or `consumed`).

**Consumed, not a focus.** A focus is a gate passed once and then forgotten; a consumed material
is a cost on every cast that keeps supply in play. It is spent only when the spell goes off: a
fizzle (§6) spends the mana and the time but keeps the gem. Only a cast paid in the caster's own
mana asks for it (§13).

**What the player knows.** The rule reads the gem's true value. A gem's worth is shown by
appraisal (`gem_worth`, the describe screen); a gem the player cannot value yet still counts,
and the spell's info page counts only the casts the player can see they carry (§12), so it never
tells a gem's worth the player hasn't learned.

**Supply, so no caster is locked out** (the softlock rule: only a world-made trap is a bug):
gems are found in loot and purses at every depth, sold by general shops and Gimmwīc's gem dealer,
and Jewelcraft's Cut raises a cheap gem's worth past a threshold (§9.2). Herbs are gathered in
the dungeons (glowing fungus) and foraged in the wild, renewably, by Herbalism, which every
druid starts with, and sold by alchemists. Corpses are everywhere. No quest or victory asks for
an M spell; every caster's lower spells need nothing.

**Crystals are not materials.** They are the mana and enchanting resource; making them a third
thing blurs both. Gems are loot with no use today, so they gain one.

### 9.2 Cutting a gem must raise its worth

**The value curve is right.** Within a size, each better cut is worth more (uncut 25 → crude 60
→ fair 100 → fine 160 → exquisite 250 → flawless 400: × 2.4, then about × 1.6 a grade); each
size is worth 3.3 to 4 times the one below. Both are monotone and stay as they are.

**The outcome rule is not.** A size step is worth 3.3 to 4 times; a cut grade 1.6. Today:

- a **first cut that reaches only crude** costs a size: an uncut medium garnet (60 gold) cut
  crude becomes a small crude garnet (36 gold): a success that loses value;
- **every re-cut** costs a size, whatever it reaches: a fair medium ruby (1200) re-cut to fine
  becomes a fine small ruby (480); even a re-cut from fair to flawless only breaks even
  (× 4 × 0.25). Re-cutting never pays.

**The new rule** (`cut::cut_outcome`):

| The check | First cut (uncut gem) | Re-cut (a cut gem) |
|---|---|---|
| Shattered (failed by 10+) | lost (as now) | lost (as now) |
| Failed | uncut, a size smaller (as now) | its cut, a size smaller (as now) |
| Reaches a cut no better than the gem's | (cannot happen) | its cut, a size smaller (as now: stone taken for nothing) |
| Reaches a better cut | **that cut, the same size** (crude too) | **that cut, the same size** |

So a Cut that improves the gem always raises its worth (× 1.56 or more), and a Cut that fails or
falls short always costs a size: re-cutting is a gamble on your Jewelcraft, with a payoff. The
"nothing left to cut" refusal of a tiny cut gem goes: a tiny gem can now be improved, and lost if
the attempt fails (a gem below the smallest size is lost, as now).

**Worked values** (the wiki's worked examples): an uncut small topaz (30 gold) cut fair is worth
120, enough for Chain lightning; an uncut medium heliodor (110) cut fair is 440, enough for
Call the elements; re-cut fine it is 704, enough for Sunfire.

## 10. The talents

Two talents, as the owner asked (#2783). Neither is a class talent; both are picked.

| Talent | Tree | Needs | Effect |
|---|---|---|---|
| **Spell in hand** | weaponcraft | a choice of weapon skill (`choice = "weapon_skill"`), `chosen = 4` | A held weapon of the chosen skill counts as a free hand. Taken again for another skill (each pick its own, as Weapon focus). |
| **Shield-hand signs** | guard | `any_weapon_skill = { of = ["light_armour", "heavy_armour"], rank = 4 }` | A held shield counts as a free hand while your rank in **its** armour skill is 4 or more: Light armour for a buckler or small shield, Heavy armour for a large or tower shield. |

A new effect kind each (`spell_hand_weapon { skill }` from the choice, `spell_hand_shield { rank
= 4 }`), read by the free-hand rule only. Both ranks are data, in the talent files. The gate now
reads the armour skills (the owner's answer 3), not the shield styles: signing past a shield is
about how well you bear it.

**With the armour skills and Battle caster:** the armour skills ease the **hindrance** (§7),
these talents lift the **hand** limit, Battle caster aims the spell. A battle mage in plate with
sword and board needs Shield-hand signs (with Heavy armour 4 for a large shield) or Spell in
hand for the sword to gesture at all, and Heavy armour ranks to make the gesture cheap.

No other talent is added (the house rule: none unless the owner asks). A silent-casting or
still-casting talent would be the obvious next one; it is not proposed.

## 11. Creatures

Creatures obey **V and S** exactly as the player does: the same `Actor` functions read their
statuses, worn armour, armour ranks, and hands. A Silenced creature can still cast its S-only
spells; a webbed one its V-only spells; a duergar priest with mace and shield can't gesture.
`creature_spell` skips a spell it can't cast now, as it skips one it lacks the mana for, so a
caster that can't cast fights on. Creatures miscast and so can fizzle, as now they miscast.

**No material** for creatures: they carry no gem pouches, and their calls are their own. Their
corpse spells keep the corpse rule as today.

**Content review** (slice 10): every `combat = "caster"` type whose gear or kit leaves it no free
hand, or whose armour hinders it beyond its spells' reach, is listed in the PR, and each is fixed
in its data (a staff, a free hand, armour ranks, a V-only list, or left so on purpose and said
why).

## 12. What the player sees

- **The abilities menu** (`a`, the spell rows): after the name, a dim tag of the components,
  `V S M` in the order they apply ("VS", "S", "VSM"), the letters from `assets/lang/` (Finnish
  gets its own: S for sanat, E for ele, A for aine, or as the translator decides). A spell that
  can't be cast now is greyed out as an unavailable ability is today, and choosing it says why:
  - a denying status: the status's own line, as `Unavailable::While` says it today;
  - `Unavailable::NoFreeHand`: "Your hands are full: this spell needs a free hand.";
  - `Unavailable::NoMaterial`: "You carry no gem fine enough." / "You carry too few herbs.".
- **The spell's info page** says the components in words ("Spoken and gestured, and a gem worth
  at least 300 gold, used up"), and how many casts the pack holds the material for, counting
  only gems whose worth the player knows. With an S spell and a hindrance above 0: "Your armour
  hinders its gestures." No number: the mana cost already shows the cost side, the miscast risk
  stays hidden.
- **The weapon skills screen** (`W`) lists Light armour and Heavy armour in their own group,
  ranks and mark bars as the others; a rank gained says "You feel more skilled at wearing light
  armour."
- **Messages:** on an M cast, "The garnet crumbles to dust." (the gem named as the player knows
  it); a fizzle says its row's message; refused casts take no time and say the reason above.
- **Perception:** components and the materials' values are spell and item data the player sees;
  their own hands, statuses, ranks, and pack are their own. A creature's components are not shown
  in the game (it would tell the player its spell list); the wiki's creature tables may.
- **Text snapshots** in `screen_snapshots.rs`: the spell rows with tags, a greyed row with each
  reason, the info page, the `W` screen with the armour group.

## 13. Scrolls, wands, rods, prayer, abilities; saves; the wiki and the docs

- **Scrolls, wands, rods:** no components and no check, so no fizzle; their magic is the item's.
  A scroll is still read aloud: Silenced's `blocks = ["read"]` stays.
- **Prayer, class actives, weapon abilities:** not spells; no components.
- **Saves:** pinned to the version; no shim. New state: the armour skills' ranks and marks, in
  the weapon skills' table. Components are data; hands and statuses are already saved. Replays
  that cast an S spell in armour or with full hands, that miscast, or that cut a gem change
  outcome; slice PRs re-create the affected ones and say so.
- **Content migration:** `components` on all 72 spells (slice 1); the `fizzle` field, two new
  rows and the renumbered table (slice 2); `spell_cost_percent` off eight objects (slice 3);
  `armour_skill` on the 19 armour objects, the two skills, retired and re-gated talents, class
  starting ranks (slice 4); Battle caster's `armour` removed (slice 5); `spell_hand` on two
  staves, `signs` on three slots, the `[two_shields]` spell fields removed, the priest's kit
  (slice 6); Cut's outcome (slice 7); `material` on six spells (slice 8).
- **The wiki** (the exact numbers): `spellcasting.md` gains **Components** (what V, S, M mean,
  what stops each, the free-hand rule, the hindrance formula); a generated table of every spell's
  components and material (`xtask/src/wiki/`, at most five columns); a generated table of each
  armour piece's weight, skill, and hindrance; the armour skills' rank tables; `miscasts.md`
  (fizzles, the check before the effect, the moved rows), `fighting-styles.md` (two shields,
  Battle caster narrowed), `gems.md` (the Cut outcome, what spells use them, the worked values)
  and `herbs.md`, `status-list.md` (generated: what each status denies), the class pages (the
  priest's kit, starting ranks), the talents' generated tables, and `TERMS.md` (components, free
  hand, hindrance, fizzle, armour skills).
- **The docs:** `docs/dev/spells.md` (components, the material rule), `caster-styles.md` (the
  grip from `grip_at`, Battle caster narrowed), `equipment.md` (`spell_hand`, `signs`,
  `armour_skill`), `mana.md` (the cost's armour term), `docs/dev/status-effects.md` (`denies`),
  `crafting.md` ("Cutting a gem"), the weapon skills' topic (the armour role), and the spec's
  magic section. `magic.md` and `miscasts-review.md` stay as history.
- **Language:** every new line in English and Finnish in the same PR.

## 14. Build slices

Small PRs, each test-first (a failing test named in the PR before the code). Order: 1, 2, 4, and
7 have no dependencies and may run in parallel; 3, 6, and 8 after 1; 5 after 3 and 4; 9 after 4
and 6; 10 after 3 and 6.

1. **Components and V.** The `components` field (required) on all 72 spells per §3.1; the
   status field `denies`; Silenced, Engulfed, Swallowed, Webbed per §4; the refusal for the player
   and the creature AI; the menu tag and the denied-status reason; the wiki's components table and
   status list. Red first: "a Silenced player casts Blink", "a Silenced player is refused Spark".
2. **Fizzles.** The check before the effect; the `fizzle` field and its loader rule; `fizz`
   reworked, `sputter` and `gutter` added, the table moved up 4, `safe_below` 75; the wiki's
   miscast page. Red first: "a fizzled Spark harms nothing and spends its mana", "a miscast row
   above `safe_below` with `fizzle` is refused".
3. **Armour by weight.** `[somatic]` in `spells.toml`; the hindrance from every armour piece's
   weight; `spell_cost_percent` retired; the hindrance only on S spells (cost, miscast); the grip
   from `grip_at`; the generated hindrance table. Red first: "Blessing costs the same in full
   plate as unarmoured"; "mithril plate hinders half of steel plate"; "a buckler alone raises
   Spark's cost".
4. **Armour skills.** `role = "armour"`, the two skills, `armour_skill` on objects (checked by
   the loader), marks from attacks and S casts, `max_dex` and `protection`; Armour training and
   Heavy armour mastery retired, Armour drill a rank raise, Stalwart re-gated; class starting
   ranks; the `W` group; the wiki's rank tables. Red first: "a blow at a player in chain mail
   trains Heavy armour", "Heavy armour rank 10 gives Dexterity cap +3".
5. **Armour skills ease casting.** `hinder` per rank on the skills' pieces; Battle caster's
   `armour` removed. Red first: "Light armour rank 10 casts Spark in studded leather at the
   unarmoured cost".
6. **The free hand.** `signs` on slots, `spell_hand` on staves (checked by the loader);
   `Unavailable::NoFreeHand`; the AI filter; two shields' spell failure retired; the priest's
   kit; the class-kit test (every class casts its starting spells in its kit). Red first: "sword
   and shield refuse Spark", "mace and buckler refuse Mend", "a quarterstaff casts Spark".
7. **Gem cuts that pay.** `cut_outcome` per §9.2; the tiny gem's refusal lifted; `crafting.md`
   and the wiki. Red first: "a fair medium ruby re-cut fine stays medium", "an uncut gem cut
   crude keeps its size".
8. **Materials.** The `material` table (gem value, herbs); the least-valuable and most-plentiful
   picks; spent only when the spell goes off; `Unavailable::NoMaterial`; the info page's count;
   creatures exempt; the wiki's gem and herb pages. Red first: "Sunfire without a gem is
   refused", "the cheaper of two qualifying gems is used up", "a fizzled Sunfire keeps its gem"
   (once slice 2 is in; else that test joins slice 2's follow-up).
9. **The two talents** (§10), their effect kinds, the talent tables. Red first: "a long sword at
   rank 4 with Spell in hand for long blades casts Spark beside a shield", "Shield-hand signs
   with Light armour 4 casts beside a small shield but not a tower shield".
10. **Creature review** (§11): the list of casters affected and each one's data fix, with a dump
    of each changed caster casting.

## 15. Questions for the owner

The first round is answered (§2.1). No question is open. Two consequences of the answers are
worth a look when the slices land, not before:

- **The middle of the armour range pays far more than today:** chain mail 22 (was 10), scale 28
  (was 20), a leather-clad ranger 9 (was 0). That follows from "light armour too" with the heavy
  end held; the armour skills win it back. If it plays too harsh, `per_kg` is one number.
- **Cut's outcome changes** (§9.2) so that cutting pays; gem prices and the gem dealer's stock
  are untouched, but a skilled jeweller can now grow a gem's worth by re-cutting. That is a new
  money source to watch in play.

## 16. Choices made along the way

- **A hindrance from weight replaces per-item percents**, rather than adding a weight term beside
  them: one home for the number, and the owner asked for weight.
- **2 % per kg, no allowance:** the owner's "all armour counts"; 2 % lands full plate on today's
  50 exactly and a full harness within a few points.
- **The armoured grip from 10 %, read before eases:** so a leather jerkin doesn't take a caster
  out of Sniper and Toucher; and every spell at that weight, V too, so the paladin trains Battle
  caster.
- **Fizzles as a row flag, low rows only:** the table stays one table picked by one total; a
  fizzle can carry a small effect of its own; the loader keeps fizzles out of the harmful half.
- **Light and heavy armour, as weapon-skill rows:** two skills hold a career's marks and match
  the design's two-sided tension (§7.1); the weapon skills' machinery (ranks, marks, `W`, talent
  gates) already does everything they need.
- **Battle caster narrowed, not folded:** its ease moves to the armour skills (one ease, one
  home); its aim and Spell guard stay, because they are about casting in a fight, not wearing.
- **Armour drill kept as a rank raise:** the warrior's level-25 milestone stays, now in the skills.
- **The priest's buckler in the pack, not a staff:** the priest keeps the mace their skill is in,
  and chooses between the buckler and their hands.
- **Refused, not penalised, without a free hand:** the owner's "needs"; and a percent penalty
  there would duplicate the armour axis.
- **All staves are spell hands**, not a caster kind of staff: the owner said "a wielded staff";
  the loader makes every staff carry the flag.
- **The tail is no spell hand:** it holds a light weapon, it makes no signs.
- **The gem's value curve kept, Cut's outcome changed:** the multipliers are sound; a re-cut that
  always cost a size was what made cutting lose worth.
- **Swīge unchanged:** uniques follow no rules.
- **No gag, no still or silent casting talent:** nothing in the game would use them yet.
- **Creatures pay no material:** a gem economy for monsters adds bookkeeping and no play.
- **Crystals stay out of materials:** they already have two jobs.
