# Attack speed by weapon group, shields, two weapons, and skill

Design document (2026-12-04) for #2834, **not yet approved**; revised the same day with the
owner's answers to its four questions (§15). Written against `origin/main` at
340c329ca. Builds on the skill-scale design (#2828, draft PR #2830: weapon and style skills on
values 0 to 999, benefits as curves over value) and the spell components design (#2783: shields,
hands, the armour skills). Nothing here is implemented; §13 cuts it into PRs.

## Contents

1. Summary
2. The owner's starting ideas, and what exists today
3. The price of an attack, after
4. Tiers: what a weapon costs to swing
5. Missile weapons, throwing, unarmed
6. Skill and style: the speedup at 100
7. One pool of "faster", capped
8. Shields
9. Two weapons
10. Talents, affixes, actives, statuses
11. Creatures
12. Balance check: damage per time
13. Build slices
14. What the player sees, and the wiki
15. The owner's decisions
16. Choices made along the way

## 1. Summary

- **Every weapon has its own `attack_cost` and a `tier`** in its object file. Four tiers, each a
  band in data: **quick** 600–750 (daggers, fists), **light** 800–900 (short blades, light
  one-handers), **standard** 900–1100 (long blades, one-handed axes, maces and spears, staves,
  bows), **great** 1300–1400 (two-handed great weapons and polearms). Inside a band the number is
  set by hand from the weapon's weight and length: heavier is slower. The loader refuses a
  weapon outside its tier's band. **A lighter material swings faster** (the owner): the cost
  scales with the item's weight against its base item's, 30 % of the change, at most 15 % either
  way (a mithril long sword 850, an adamantium one 1130: #2855's weights, mithril 40 and
  adamantium 150).
- **Every weapon skill and style gets one number: its speedup at value 100**, a straight line from
  0 at value 0 (#2830's pair-form curve, two points). The old per-rank `speed` steps go. Great
  blades and polearms 20 %, unarmed and the missile skills 20 %, the other weapon skills 15 %;
  styles 10–15 % (Great Weapon 10, Marksman 15, Skirmisher 15, Duelist 10, Brawler 10, Staff
  fighter 10).
- **One pool of "faster"**: skill, style, Celerity affixes, and passive talents add their
  percents; the pool is **capped at 50 %** off the weapon's cost. Slowdowns stay outside it.
- **A shield is a multiplier** on every attack made beside it, by its **size and its weight**
  (the owner): a `bulk` percent on the shield plus 2 % per kilogram it weighs as made. Steel:
  buckler ×1.05, small ×1.10, large ×1.20, tower ×1.34; a mithril tower shield ×1.19. Sword and
  Board takes off half the slow at 100, in a straight line from 0.
- **Two weapons**: one round of both blows costs **(main price + off-hand price) × m**, where m
  falls in a straight line with **Twin Blades** from **1.2 at value 0 to 0.5 at 100** (the
  owner). Two weapons pass one weapon at about value 64, and a master's pair does about 1.9× a
  single weapon's damage per time (today 1.6×) and a fifth more than a master's great sword,
  level with one once the great sword's Iron grip is counted (§9).
- Iron grip and Thrower keep their speed and join the pool; Blood frenzy, stances, statuses,
  burden, and weapon actives stay as they are. Creature types' `attack_cost` stays an override.
- Great weapons trail one-handed weapons by little untrained and lead them at 50 and 100, by more
  against armour (§12's table): slower is not worse.

## 2. The owner's starting ideas, and what exists today

The owner (#2834): speed tiers by group, daggers < short blades < long blades << great weapons
and polearms; weapons in a group roughly equal, exact numbers from the weapon's base data; a
shield as a flat multiplier above 1; two weapons as (main + off-hand) × a multiplier above 1
that falls with skill toward about 0.5; for each weapon skill and style a designed speedup at
value 100, spread evenly; then whether some weapon types keep their speed talents.

Today, one chain prices every attack, `World::attack_price`
(`crates/ascmearc-core/src/world/turn/schedule.rs`; bump, bash, smite, palm strikes, shots,
throws, kicks, creature attacks, actives):

1. **Base cost**: the creature type's `attack_cost`, else the weapon's `attack_cost`, else
   `actions.toml` (melee, shoot, throw, kick, reload: 1000). Seven weapons set one: great axe,
   great sword, maul 1200; glaive, halberd 1100; rapier, stiletto 900. Then the Celerity affixes'
   attack speed, at most 50 % faster (`World::attack_cost`).
2. **Weapon skill + style `speed`**, percent off: per-rank lists on daggers (30 at rank 10),
   short blades 25, unarmed 30, bows 25, slings 25, thrown 30; Great Weapon 20, Marksman 25,
   Skirmisher 30. None on long blades, great blades, axes, maces, spears, polearms, staves.
3. **Stance** (Coward ×1.25), **Iron grip** (two-handed melee ×0.9), **Blood frenzy** (melee
   while raging ×0.8), **two shields** (×1.5 eased by their style), **attack-only statuses**
   (Walled ×1.25), then **every action's** burden, Bloated, cold-blooded, and status costs
   (Hasted 75, Staggered 150, …).
4. **After**: a crossbow's `reload` (1000, eased by skill, Marksman, Rapid reload); Rapid shot
   (10 % off for focus); weapon actives' percents.

**Two weapons** strike together for the main hand's price (at −4 and −8 to hit, eased by Twin
Blades). A shield costs no time. Weight, `light_weapon`, and Dexterity play no part.

What this gives: most of the arsenal swings at 1000, daggers are fast only once trained (rank
5+), the great weapons are 10–20 % slower and get it back from Great Weapon and Iron grip, and a
second weapon is a free blow. The tiers the owner describes barely exist.

## 3. The price of an attack, after

```
cost   = the creature type's attack_cost, else the weapon's attack_cost (its tier)
         × its material's swing (§4), else actions.toml (melee, shoot, throw, kick)
pool   = skill speed(value) + style speed(value) + Celerity + passive talents   (percent, ≤ 50)
price  = cost × (100 − pool) / 100                              rounded down, at least 100
price  = price × curses' slowness (affixes that slow, as today)
two weapons:  price = (main hand's price + off hand's price) × m(Twin Blades) / 100
shield beside the blow:  price = price × (100 + shield slow × (100 − Sword and Board ease) / 100) / 100
then, unchanged and in today's order: stance, Blood frenzy, two shields, attack-only statuses,
every action's burden, Bloated, cold-blooded, statuses; a crossbow's reload; weapon actives
```

Every multiplier is `percent_of` on integers, as today: no floats, deterministic, the order fixed
in one function. The steps that change are the first four; the rest of `attack_price` stays
line for line.

## 4. Tiers: what a weapon costs to swing

**Where the numbers live.** Each weapon object gets `tier = "quick" | "light" | "standard" |
"great"` and an `attack_cost` (both required on `kind = "weapon"` and launchers). The tiers are a
table in `assets/data/actions.toml`, beside the action costs they replace for weapons:

```toml
# A weapon's tier is how quick it is in the hand (#2834): its own attack_cost must fall in its
# tier's band. Bands may touch; the light and standard bands share 900.
[weapon_tiers]
quick    = { low = 600,  high = 750 }
light    = { low = 800,  high = 900 }
standard = { low = 900,  high = 1100 }
great    = { low = 1300, high = 1400 }
```

**Why a tier and a cost, not a formula from weight.** The owner asked for the numbers inside a
group to come from the weapon's base. Its weight is the natural base, and the table below is set
from it (heavier is slower inside a band), but as numbers written by hand, not computed: across
weapons, weight alone misleads (a halberd is no slower in the hand than its 5.5 kg against a
great sword's 3.5 says), and a written number is one line to tune, the band check keeping it
honest. The material is the one place weight does decide (below).

**Why the tier is the weapon's, not the skill's.** Skills mix heft: axes hold the hand axe (1.3
kg, light) and the great axe (5 kg, two-handed); maces the club and the maul. The owner's groups
(daggers, short blades, long blades, great weapons and polearms) are how a weapon handles, which
is the weapon's.

| Weapon | Skill | Weight | Damage | Tier | Cost today | Cost after | Seconds |
|---|---|---|---|---|---|---|---|
| knife | daggers | 0.2 kg | 1d3 | quick | 1000 | 650 | 3.9 |
| stiletto | daggers | 0.3 kg | 1d4 | quick | 900 | 650 | 3.9 |
| dagger | daggers | 0.45 kg | 1d4 | quick | 1000 | 700 | 4.2 |
| (fists) | unarmed | — | 1d3 | quick | 1000 | 700 | 4.2 |
| short sword | short blades | 1.1 kg | 1d6 | light | 1000 | 800 | 4.8 |
| scimitar | short blades | 1.5 kg | 1d6 | light | 1000 | 850 | 5.1 |
| hand axe | axes | 1.3 kg | 1d6 | light | 1000 | 900 | 5.4 |
| rapier | long blades | 1.1 kg | 1d6 | standard | 900 | 900 | 5.4 |
| club | maces | 1.4 kg | 1d6 | standard | 1000 | 950 | 5.7 |
| javelin | spears | 1.0 kg | 1d6 | standard | 1000 | 950 | 5.7 |
| quarterstaff | staves | 2.0 kg | 1d6 | standard | 1000 | 950 | 5.7 |
| long sword | long blades | 1.8 kg | 1d9 | standard | 1000 | 1000 | 6.0 |
| mace | maces | 2.7 kg | 1d8 | standard | 1000 | 1000 | 6.0 |
| spear | spears | 1.8 kg | 1d8 | standard | 1000 | 1000 | 6.0 |
| ironwood staff | staves | 2.5 kg | 1d8 | standard | 1000 | 1000 | 6.0 |
| war hammer | maces | 2.3 kg | 1d8 ×3 | standard | 1000 | 1050 | 6.3 |
| battle axe | axes | 2.6 kg | 1d8 ×3 | standard | 1000 | 1050 | 6.3 |
| morning star | maces | 3.0 kg | 2d4 | standard | 1000 | 1050 | 6.3 |
| trident | spears | 2.0 kg | 1d8 | standard | 1000 | 1050 | 6.3 |
| great sword | great blades | 3.5 kg | 2d6 | great | 1200 | 1300 | 7.8 |
| glaive | polearms | 5.0 kg | 1d10 | great | 1100 | 1300 | 7.8 |
| halberd | polearms | 5.5 kg | 1d10 ×3 | great | 1100 | 1350 | 8.1 |
| great axe | axes | 5.0 kg | 1d12 ×3 | great | 1200 | 1400 | 8.4 |
| maul | maces | 6.0 kg | 2d6 ×3 | great | 1200 | 1400 | 8.4 |

(Seconds at speed 1000 with no skill: cost × 6 / 1000.) Where weight alone would mislead, a
weapon's crit multiplier or reach decided: the ×3 weapons sit at the slow end of their band
(battle axe, war hammer, halberd, great axe, maul), the rapier at the quick end of standard
because a thrusting blade is quick for its length. The staves are two-handed but standard: a
staff is a quick weapon whose damage is low; Iron grip's gate still names them (§10).

**The gap the owner asked for** ("long blades << great weapons"): 1000 → 1300–1400, 30–40 %
slower, against today's 10–20 %. A first pass at 1450–1500 made the great weapons trail a long
sword by a fifth to more than a quarter untrained (§12's model), so the band stops at 1400.

**A lighter material swings faster** (the owner, 2026-12-04). A weapon made of another material
than its base item (#193: "a mithril long sword") weighs what the materials' `weight` makes it,
part by part (`materials/README.toml`); its cost moves with that weight:

```
W      = the item's weight × 100 / its base item's weight        (percent; parts already weighed)
swing  = 100 + ⌊(W − 100) × material_share / 100⌋, kept within 100 ± material_bound
cost   = the base item's attack_cost × swing / 100                rounded down
```

Both numbers live in `[weapon_tiers]` in `actions.toml` beside the bands: `material_share = 30`
(a weapon half the weight is 15 % quicker, not twice as quick: the hand, the balance, and the
wielder's arm are most of a swing) and `material_bound = 15`. No new number on the materials: their
`weight` (steel 100) is already in data and already drives burden and casting hindrance, so one
fact moves all three, and a material that is lighter in the pack is always lighter in the hand. A
second per-material speed could disagree with its weight, and nothing it would say is missing.

| Material (`weight`) | W on a steel weapon | swing | long sword 1000 | dagger 700 | great sword 1300 |
|---|---|---|---|---|---|
| aluminium, duralumin (34, 36) | 34–36 | 85 (bound) | 850 | 595 | 1105 |
| mithril (40) | 40 | 85 (bound) | 850 | 595 | 1105 |
| dragonbone (55) | 55 | 86 | 860 | 602 | 1118 |
| bone (60) | 60 | 88 | 880 | 616 | 1144 |
| stone, flint (80) | 80 | 94 | 940 | 658 | 1222 |
| steel, iron (100) | 100 | 100 | 1000 | 700 | 1300 |
| bronze (112), copper (114) | 112–114 | 103–104 | 1030–1040 | 721–728 | 1339–1352 |
| silver (134) | 134 | 110 | 1100 | 770 | 1430 |
| lead (144) | 144 | 113 | 1130 | 791 | 1469 |
| adamantium (150), gold (246) | 150–246 | 115 (bound) | 1150 | 805 | 1495 |

(Mithril and adamantium at #2855's weights, 40 and 150: both at the bound on an all-metal
weapon; a long sword's leather grip keeps its adamantium one at 113, 1130. Rows for every
material a weapon's `made_of` allows; whether a given weapon may be made of a
given one is its own list's business.) Against a wooden base the same rule runs from wood's 40:
a club or quarterstaff of bone (60, W 150) is 15 % slower (950 → 1092), of dragonbone (55, W
137) 11 % (950 → 1054); a weapon of its own wood is 100.

**A material may carry a weapon out of its band**, by at most 15 %: the bands bound the base
items, `material_bound` bounds the material. Clamping to the band would give a mithril great
sword nothing (it sits at the band's floor) and the owner's yes would only reach the middle of
each band. So a mithril long sword (850) swings like a short sword and a mithril great sword
(1105) like a war hammer: mithril is found from item level 20, dear and rare, and this is its
"quicker in the hand" (its file's own note). The tier word in the description stays the base's
(a mithril great sword is still "a heavy weapon"). Adamantium's 15 % slower (13 % on a long
sword) is its price for a die more of damage.

**Loader checks**: `material_share` in 0 to 100 and `material_bound` in 0 to 50; every base
weapon's `attack_cost` in its tier's band (a variant is never checked against the band: the bound
already limits it). A content test walks every weapon × every material its `made_of` allows and
asserts the cost is within the base's cost ± the bound and at least 100; the wiki's weapons table
lists the lightest and heaviest.

**Uniques** carry their base's tier and cost, with the material's swing, unless their file sets
its own `attack_cost`, which is then final (uniques follow no rules; the band check skips
`uniques/`).

## 5. Missile weapons, throwing, unarmed

- **Launchers** take the standard tier for the shot: sling 900, short bow 900, composite bow
  1000, long bow 1100, crossbow and heavy crossbow 1000. A bow's draw is the time; its reach and
  safety are the reward, so no launcher is quick.
- **Crossbows** keep their `reload` (1000, `actions.toml`) and its eases (crossbows skill 60 %,
  Marksman 40 %, Rapid reload). The heavy crossbow's reload becomes its own `reload_cost = 1500`
  on the object (a windlass), read before the eases: shot plus reload 2500 untrained against
  the crossbow's 2000, the eases cutting both alike.
- **Throwing**: a weapon balanced for throwing (one with `range`: dagger, hand axe, javelin,
  spear, rocks) is thrown at the `thrown` skill row's `attack_cost = 900`; anything else at
  `actions.toml`'s `throw` 1000. Thrown speed comes from the thrown skill and Skirmisher, not the
  weapon's melee tier: a thrown dagger is not a stab. Creatures' `[throw] cost` (giants'
  boulders, 1500–2000) stays an override.
- **Unarmed** fists are quick (700), as a dagger: the unarmed skill and Brawler are the monk's
  and the brawler's whole kit, and a punch is the quickest blow there is. Kicks keep
  `actions.toml`'s `kick` 1000 (a kick is a heavier blow; Roundhouse hits everyone for one).
- **Shield bash** as its own attack (Two Shields, the bash action): `shield_bash` row
  `attack_cost = 1000`, the shield's `slow` not applied (the shield is the weapon).

## 6. Skill and style: the speedup at 100

Every weapon skill and style row carries one `speed` curve in #2830's pair form, **two points**:

```toml
speed = [[0, 0], [100, 15]]   # percent off, straight from 0 to 15, level after 100
```

So each skill point is worth the same (daggers at 15 % over 100 points: +1 % every 6.7
points), as the owner asked, and nothing jumps at the tens. Past 100 it is level (#2830 owner
question 1 decides whether curves rise past 100; if they do, this follows).

| Skill | Speed at 100 | Today at rank 10 | Why |
|---|---|---|---|
| daggers, short blades | 15 | 30, 25 | the tier already made them quick; 30 more on 700 stacked toward a stab every 2.5 s |
| long blades, axes, maces, spears, staves | 15 | 0 | every weapon now trains toward quickness, as the owner asked |
| great blades, polearms | 20 | 0 | skills that hold only great weapons: the slowest tier gains most, closing the gap a little with mastery |
| unarmed | 20 | 30 | the monk's identity; still the quickest blow at mastery (700 → 560) |
| bows, slings, thrown | 20 | 25, 25, 30 | the archer's tempo is the class |
| crossbows | 0 (reload 60, unchanged) | 0 | a crossbow's time is its reload; its skill already eases that |
| shield bash | 10 | 0 | a bash is a shove; a little |
| **Styles** | | | |
| Great Weapon | 10 | 20 | with great blades or polearms at 20: 30 % for a master, 1300 → 910 |
| Marksman | 15 (reload 40, unchanged) | 25 | the bow's skill carries most |
| Skirmisher | 15 | 30 | thrown 20 + 15: a master throws every 3.0 s |
| Duelist | 10 | 0 | one weapon and a free hand: footwork |
| Brawler | 10 | 0 | the second half of the unarmed kit |
| Staff fighter | 10 | 0 | the staff's spin |
| Twin Blades | (m, §9) | 0 | its speed is the pair's multiplier |
| Sword and Board | (ease, §8) | 0 | its speed is easing the shield |
| Two Shields | `ease_slow` 0 → 50, straight | 0 → 50 by rank | unchanged, spread evenly |
| Sniper, caster styles | 0 | 0 | a spell's time is the spell's |

Skill and style add (both into the pool, §7), as today.

## 7. One pool of "faster", capped

Today the Celerity affixes multiply first (capped at 50 %), then skill and style percent off,
then Iron grip ×0.9 and others; a dagger master with three Celerity pieces reaches about a
third of its cost. After, **every passive speedup adds into one percent, capped at 50**:

- the weapon skill's and the style's `speed` (§6);
- Celerity affixes' attack speed (the affix values unchanged: 5–8 % at item level 1 to 16–22 %
  at 40);
- passive talents that make attacks quicker: Iron grip (10, two-handed melee), Thrower (10,
  thrown).

Why additive: one number the wiki can state and a player can sum, and a cap that means what it
says: no attack drops below half its weapon's cost from gear and training. Why 50: today's
Celerity cap, kept as the whole pool's. A great-weapon master (30) with Iron grip (10) and one
Celerity ring (10) is at the cap: 1300 → 650, a great sword as quick as an untrained dagger; a
dagger master at the cap is 350 (2.1 s), still checked by Protection (§12).

**Outside the pool**, as multipliers: curses that slow (up to 100 % slower, as today), stances,
Blood frenzy (a state, not a passive), statuses (Hasted, Staggered…), burden, the actor's
speed. Weapon actives and Rapid shot keep their own percents (paid for).

## 8. Shields

A shield on the arm makes every attack beside it dearer, by its **size and its weight** (the
owner, 2026-12-04): size is how much of it the swing must go round, weight how much the arm
carries while it swings.

```
slow   = bulk + the shield's weight as made (grams) × slow_per_kg / 1000     rounded down
ease   = Sword and Board's ease_shield(value)                          percent of the slow
price  = price × (100 + slow × (100 − ease) / 100) / 100               each step rounded down
```

- **`bulk`**, on the shield object (`assets/data/objects/*shield*.toml`, `buckler.toml`): the
  size part, fixed by the shape, so a material never changes it. Buckler 2, small 5, large 8,
  tower 10.
- **`slow_per_kg = 2`**, in a `[shields]` table in `actions.toml`: the weight part. It reads the
  shield's weight as made, so the material counts (`materials/README.toml` `weight`): a wooden or
  mithril shield slows less, an adamantium one more, as with weapons (§4).
- **`ease_shield = [[0, 0], [100, 50]]`** on Sword and Board (#2830's pair form, 0 to 999,
  level past 100): half of the slow gone at mastery, in a straight line from nothing at 0. A
  percent of the slow, not points off, so it scales with both parts: a master still feels a tower
  shield, and feels a buckler hardly at all.

| Shield | Material | Weight | bulk + weight | Sword and Board 0 | 50 | 100 |
|---|---|---|---|---|---|---|
| buckler | iron, steel | 1.5 kg | 2 + 3 | ×1.05 | ×1.03 | ×1.02 |
| | wood, mithril | 0.6 kg | 2 + 1 | ×1.03 | ×1.02 | ×1.01 |
| | adamantium | 2.25 kg | 2 + 4 | ×1.06 | ×1.04 | ×1.03 |
| small shield | iron, steel | 2.5 kg | 5 + 5 | ×1.10 | ×1.07 | ×1.05 |
| | wood, mithril | 1.0 kg | 5 + 2 | ×1.07 | ×1.05 | ×1.03 |
| | adamantium | 3.75 kg | 5 + 7 | ×1.12 | ×1.09 | ×1.06 |
| large shield | iron, steel | 6 kg | 8 + 12 | ×1.20 | ×1.15 | ×1.10 |
| | wood, mithril | 2.4 kg | 8 + 4 | ×1.12 | ×1.09 | ×1.06 |
| | adamantium | 9 kg | 8 + 18 | ×1.26 | ×1.19 | ×1.13 |
| tower shield | iron, steel | 12 kg | 10 + 24 | ×1.34 | ×1.25 | ×1.17 |
| | wood, mithril | 4.8 kg | 10 + 9 | ×1.19 | ×1.14 | ×1.09 |
| | adamantium | 18 kg | 10 + 36 | ×1.46 | ×1.34 | ×1.23 |

(At #2855's weights, mithril 40 and adamantium 150; at the earlier 50 and 120 the adamantium
tower shield was 10 + 28.)

The trade stays per shield: more cover (`shield` Defence 1, 1, 2, 3), slower blows. A wooden
shield is quicker and gives less (the material's `defence`); an adamantium tower shield is the
slowest thing on an arm and gives Defence 6. Sword and Board's other benefits (`shield`
Deflection, `bash` free-bash chance) are unchanged: the style rewards the shield, the shield costs
the swing.

**Loader checks**: `bulk` required on every `kind = "shield"` object, 0 to 50; `slow_per_kg` 0 to
10; a content test that every shield × material its `made_of` allows slows by at most 50 (the
heaviest, adamantium tower, is 46 at #2855's weights; it was 38 at the earlier 120).

**What it applies to**: melee blows and throws made by someone with a shield on the off arm.
Not to a shield bash (the shield is the weapon), not to two shields (their own `[two_shields]
slow` 50, eased by their style, already prices that grip; a second per-shield slow would count
it twice), not to spells (#2783's free hand rules cover those).

Why a multiplier and not a flat price: it scales with the weapon, so a shield costs a great
weapon user nothing (they can't hold one) and a dagger user the same share as a mace user.

## 9. Two weapons

One attack with a weapon in each hand makes both blows (as today) and costs

```
price = (main hand's price + off hand's price) × m / 100
m(value) = Twin Blades: [[0, 120], [100, 50]]   # percent, straight; level past 100
```

Each hand's price is that weapon's cost less its own skill's speed (the off hand's dagger trains
daggers) and the shared pool's other parts (style, Celerity, talents), §7, each capped as one
attack. The off hand stays `light_weapon` only, the to-hit penalties (−4/−8) and Twin Blades'
eases are unchanged.

**Which skill drives m**: Twin Blades, the style of that grip (`grip = "two_weapons"`): the
practised rhythm of two hands is the style, not either weapon.

**1.2 → 0.5** (the owner, 2026-12-04). At m = 1 two weapons cost exactly two single attacks,
made at worse to-hit: worse than one weapon. So untrained two-weapon fighting is clumsy (m 1.2),
reaches m = 1 near value 29, and the pair overtakes one weapon only where the to-hit penalties
are mostly eased, about value 64 (between 50 and 70 below, the ratio taken straight between
them). A long sword and a dagger, damage per 6 s (§12's model; the "at 0.6" column is the first
draft's):

| Twin Blades | m | Pair, Pv 0 | (at 0.6) | Long sword, Pv 0 | Pair, Pv 4 | Long sword, Pv 4 |
|---|---|---|---|---|---|---|
| 0 | 1.20 | 0.76 | 0.76 | 3.45 | 0.42 | 2.07 |
| 30 | 0.99 | 3.10 | 3.01 | 5.81 | | |
| 50 | 0.85 | 4.88 | 4.61 | 6.66 | 3.00 | 4.66 |
| 70 | 0.71 | 11.79 | 10.73 | 10.53 | | |
| 100 | 0.50 | 35.41 | 29.51 | 18.66 | 27.97 | 15.50 |

**A master's pair now beats a master's great sword**: 35.4 against 29.8 at Protection 0 (1.19×),
27.97 against 27.15 at Protection 4 (1.03×); against the long sword alone it is 1.9× (1.8× at
Protection 4; today 1.6×). The off hand's flat bonuses (Strength, skill damage, affixes, sneak)
count twice, and they are what Protection soaks, so the lead melts against armour.

**What keeps it in check, already in the rules** (the table counts no talents and no affixes):

- **Iron grip** (+10 into the pool, two-handed melee only, §10): a great-sword master with it
  swings at 1300 × 60 % = 780 instead of 910, 34.8 at Protection 0 (level with the pair's 35.4)
  and 31.7 at Protection 4 (ahead of the pair's 28.0). Twin Blades has no such talent: its speed
  is m.
- **The off hand's tier**: `light_weapon` only, so the second blow is a quick or light weapon's
  dice (1d4–1d6), never a second long sword: the pair's damage is a long sword's plus a dagger's.
- **The to-hit penalties** (−4 main, −8 off) are in the table, eased by Twin Blades; untrained,
  the pair does a fifth of a long sword.
- **The pool's cap** applies per hand: Celerity and the skills cannot push either hand below half
  its cost, the same cap the great sword meets.
- **No shield** and no reach: the pair gives up a shield's Defence and Sword and Board's
  Deflection, and the polearms' reach.

So no counterweight is proposed: at mastery and with each build's own talent the pair and the
great weapon are level against light armour and the great weapon is ahead against heavy, and the
pair's edge is paid for by a long, clumsy climb (behind one weapon until about value 64). If
playtesting shows pairs dominating, the knob is one number, the 50 in Twin Blades' `m` curve (a
playtest watch item, §15).

The early cost is the change players will feel: a fighter who picks up a second dagger at value
0 is much worse off than today, where the second blow is free. That is the owner's idea (start
above 1) and it makes Twin Blades a commitment.

## 10. Talents, affixes, actives, statuses

| Thing | After | Why |
|---|---|---|
| Per-rank `speed` lists (6 weapon skills, 3 styles) | gone; §6's two-point curves | the owner's "old per-rank steps go away" |
| Celerity affixes | into the pool, values unchanged; the 50 % cap becomes the pool's | §7 |
| Iron grip (`two_handed_price -10`) | +10 into the pool, two-handed melee; gate unchanged (great blades, polearms, staves) | the slowest tier keeps a talent to close its gap: a real choice for a great-weapon build |
| Thrower (speed 10) | +10 into the pool, thrown | keeps the thrower build its tempo |
| Rapid reload | unchanged (reload) | reload is not the pool |
| Rapid shot (10 % for focus) | unchanged, after the pool | paid per shot: an active, not a passive |
| Blood frenzy (×0.8 while raging) | unchanged, outside the pool | a state, like Hasted |
| Practised technique, weapon actives | unchanged | |
| Stances (Coward ×1.25) | unchanged | |
| Actor speed talents (Quick, Fleet-footed, Ponderous, gifts) | unchanged | they speed every action, not attacks |

**Should more weapon types keep speed talents?** No new ones (agents add no talents unless the
owner asks). The two kept (Iron grip, Thrower) sit where the tiers leave a gap worth a pick:
great weapons slowest, thrown weapons outside the melee tiers. Daggers and short blades need
none: they start quick.

## 11. Creatures

- A creature type's own `attack_cost` (marilith 500, drow blademaster 600, balor and two-headed
  troll 700, …) **stays an override** of the weapon's: it is that creature's design, and a
  marilith's six arms are not a dagger.
- **Armed creatures without one** now swing their weapon's tier: an orc with a great axe slows
  from 1200 to 1400, a kobold with a dagger quickens from 1000 to 700. They also get their
  weapon skill's speed by value (#2830 §9, creatures' ranks become values) and their style's.
  The armed peoples were tuned at 1000. Slice 5 lists every armed type's attack time before and
  after (a dump over `assets/data/creatures/`) and moves anything that shifts its threat by more
  than about 20 % (a type `attack_cost`, or a different weapon), as a content pass in that PR.
- Creatures with shields or two weapons follow §8 and §9 like the player.

## 12. Balance check: damage per time

Expected damage per 6 seconds (cost 1000) of one attacker, made with the rules' numbers:
the 2d12 hit roll (hit on 14 or more after to-hit: an even fight), the weapon's dice, threat and
crit, Strength +2, the skill's `to_hit` and `damage` at value 0, 50, 100 (#2830's curve at the
tens), the Great Weapon style at the same value for the great weapons, and the speeds of §6
(old: today's ranks). Protection soaks as `combat::soak` does (⌈Pv/2⌉ to Pv per hit). Not
counted: affixes, talents, sneak attacks, free blows, the other styles. The numbers compare
weapons with each other, not with monsters.

| Weapon | Cost | Pv 0, value 0 | 50 | 100 | Pv 4, value 0 | 50 | 100 |
|---|---|---|---|---|---|---|---|
| knife | 650 | 2.88 (1.87) | 6.05 (3.83) | 15.83 (12.50) | 0.76 (0.50) | 2.62 | 10.97 |
| dagger | 700 | 3.12 (2.18) | 6.50 (4.43) | 16.34 (13.89) | 1.15 (0.81) | 3.32 | 11.83 |
| stiletto | 650 | 3.43 (2.48) | 7.18 (5.05) | 17.91 (15.71) | 1.31 (0.95) | 3.75 | 13.04 |
| short sword | 800 | 3.36 (2.69) | 7.78 (5.76) | 16.33 (14.81) | 1.64 (1.31) | 4.99 | 12.38 |
| scimitar | 850 | 3.24 | 7.51 | 15.70 | 1.62 | 4.89 | 11.98 |
| fists | 700 | 2.67 (1.87) | 6.87 (4.55) | 20.42 (16.33) | 0.71 | 3.59 | 15.62 |
| rapier | 900 | 3.06 | 6.22 | 18.34 | 1.53 | 3.99 | 14.83 |
| long sword | 1000 | 3.45 (3.45) | 6.66 (6.16) | 18.66 (15.86) | 2.07 (2.07) | 4.66 | 15.50 |
| hand axe | 900 | 2.95 | 6.85 | 20.27 | 1.42 | 4.62 | 17.11 |
| battle axe | 1050 | 3.00 | 6.64 | 18.73 | 1.69 | 4.73 | 16.02 |
| mace | 1000 | 3.07 | 5.99 | 15.98 | 1.69 | 3.99 | 12.97 |
| war hammer | 1050 | 3.00 | 6.01 | 16.57 | 1.69 | 4.10 | 13.70 |
| morning star | 1050 | 3.15 | 6.06 | 15.85 | 1.84 | 4.15 | 12.98 |
| spear | 1000 | 3.15 | 7.29 | 18.90 | 1.78 | 5.06 | 15.74 |
| quarterstaff | 950 | 2.72 | 4.83 | 12.26 | 1.28 | 2.72 | 9.09 |
| great sword | 1300 | 3.43 (3.72) | 9.15 (8.87) | 29.81 (28.26) | 2.37 (2.57) | 7.47 | 27.15 |
| glaive | 1300 | 2.85 (3.36) | 8.15 (8.62) | 27.97 (28.93) | 1.79 (2.11) | 6.47 | 25.32 |
| halberd | 1350 | 2.70 | 7.89 | 27.49 | 1.68 | 6.27 | 24.93 |
| great axe | 1400 | 2.96 (3.45) | 8.00 (8.60) | 25.89 (28.32) | 1.98 (2.31) | 6.49 | 23.59 |
| maul | 1400 | 3.14 (3.66) | 7.80 (8.38) | 25.52 (27.92) | 2.16 (2.51) | 6.29 | 23.08 |
| long sword + small shield | 1000 ×1.10, eased (§8) | 3.13 | 6.22 | 17.77 | 1.88 | 4.36 | 14.76 |
| long sword + dagger (§9) | (1000 + 700) × m | 0.76 | 4.88 | 35.41 | 0.42 | 3.00 | 27.97 |

(In brackets: today, where it differs.) What it says:

- **Heavy is not strictly worse.** Untrained, a great weapon does 78–99 % of a long sword's
  damage per time (the great sword level with it), and against Protection 4 they are about level
  (1.7–2.4 against 2.07). From value 50 the great weapons lead the long sword by 17–37 %, at 100
  by 37–60 %, from their big damage lists (+12 at 100) and Great Weapon's damage. A first pass
  at 1450–1500 left them a fifth to more than a quarter behind untrained: hence the band's 1400
  top.
- **Quick weapons pay at the armour.** Every flat bonus (Strength, skill damage, affixes) counts
  per blow, so a dagger gains most from speed against Protection 0, and loses most to Protection
  4 (soaked per blow). Daggers and fists are now worth carrying untrained; at mastery they trail
  the one-handers a little and keep their real edges (sneak attacks, threat, the off hand,
  throwing), which this table does not count.
- **The one-handers sit close together** (15–20 at 100; the staves lower, 12–13, as their
  damage lists are): tiers do not crowd them out.
- **Two weapons lead at mastery** (35.4: 1.9× the long sword, 1.19× the great sword; §9 says
  what keeps it in check). Steel weapons throughout: a mithril weapon is up to 15 % quicker (§4),
  so its damage per time is up to 1/0.85 = 1.18× its row.
- **Found on the way, left for playtesting** (the owner): the axes skill's damage list (+12 at
  100) was written for the great axe and also serves the hand axe, which is the strongest
  one-hander at mastery (20.3). A playtest watch item (§15).

The script that made this table is small; slice 1 adds it as a test-only helper so the table in
the wiki's worked example is checked (§14).

## 13. Build slices

Test-first (`ops/agents/rules.md`): each slice names the test written first and how it failed.
Slices 3, 4 (Sword and Board's ease) and 5 need #2830's values and pair-form curves (they start
from `main` after its first slices merge); 1 and 2 do not.

1. **Tiers and costs** (data + loader). `[weapon_tiers]` in `actions.toml`; `tier` and
   `attack_cost` on every weapon and launcher (§4, §5 table), `reload_cost` on the heavy
   crossbow, `attack_cost` on the `thrown` and `shield_bash` rows; `material_share`,
   `material_bound`, and the material's swing (§4). Red first: a content test that every
   weapon's cost lies in its tier's band (fails: no tier field), an `attack_price` test that a
   dagger costs 700 and a great axe 1400 (fails: 1000 / 1200), and one that a mithril long sword
   costs 850 and an adamantium one 1060 (fails: 1000; 1130 since #2855's weights). Wiki: the
   weapons table gets tier, seconds, and the material range.
2. **The pool** (`attack_price`): skill + style + Celerity + Iron grip + Thrower added, capped at
   50, curses outside. Red: a dagger master with Celerity 30 and a 50-capped case (today
   multiplies; fails on the number).
3. **Speed curves** (after #2830): the per-rank `speed` lists replaced by §6's two-point curves;
   the wiki's skill tables show speed at 0/50/100. Red: daggers at value 50 take 7 % off (fails:
   today's list gives 5 at rank 5).
4. **Shields** (the ease after #2830): `bulk` on the four shields, `[shields] slow_per_kg`,
   `ease_shield` on Sword and Board, applied to melee and throws beside a shield, not to bashes
   or two shields. Red: a long sword blow beside a steel tower shield costs 1340, beside a
   mithril one 1190 at Sword and Board 0 (#2855's weights), and beside the steel one 1170 at
   100 (fails: 1000).
5. **Two weapons** (after #2830): `(main + off) × m`, Twin Blades' `m` curve, per-hand skill
   speed. Red: dagger + dagger (daggers at 0) cost 1680 at Twin Blades 0, 1190 at 50, and 700
   at 100 (fails: 700 at 0 and 50; 100 matches today by coincidence). Then the
   creature sweep (§11): a dump of every armed type's attack time before and after, read, and
   any content moves in the same PR. A replay with a two-weapon fighter, created and verified.

Each slice updates `docs/dev/weapon-skills.md` and `docs/dev/combat.md` (attack price), the
wiki (§14), and `assets/lang/` (en and fi) for any new words.

## 14. What the player sees, and the wiki

- **In the game**, no numbers (hidden numbers stay hidden): a weapon's description names its
  tier in words, "a quick weapon", "a heavy weapon, slow to swing" (no word for standard); a
  shield's description says it slows blows when its steel slow is 20 or more (large, tower), and
  a weapon of another material says it is "light in the hand" or "heavy in the hand" when its
  swing is 90 or less, 110 or more. New lines in
  `assets/lang/en/` and `fi/`.
- **The wiki states it exactly** (`xtask/src/wiki/`): the weapons table gets a tier column and
  seconds per blow and the material range; the weapon skill and style tables a speed column at
  0/50/100; the shields table its slow by material at Sword and Board 0/50/100 (§8's table); a section "How long a blow takes" on the combat page with §3's chain in plain
  words and a worked example box (a great sword master with Iron grip; a pair of daggers at
  Twin Blades 50), checked by `cargo test -p xtask`.

## 15. The owner's decisions

Answered on the PR, 2026-12-04; written in above.

1. **Two weapons' floor: 0.5**, not the first draft's 0.6 (§9). A master's pair does 1.9× one
   weapon and beats a master's great sword by a fifth at Protection 0, by 3 % at Protection 4;
   Iron grip brings the great sword level. No counterweight; the 50 is the knob if playtesting
   says otherwise.
2. **A lighter material swings faster**: yes (§4). The cost scales with the item's weight
   against its base item's, 30 % of the change, bounded at ±15 %, and may leave the tier's band
   by that much. Both numbers in `actions.toml`; the materials' existing `weight` drives it.
3. **Shields slow by weight and size**, eased by Sword and Board (§8): `bulk` per shield plus 2 %
   per kilogram as made; Sword and Board takes off up to half at value 100.
4. **The axes damage list and the hand axe: left** for playtesting (§12).

**Playtest watch items**: two weapons at mastery against great weapons (Twin Blades' 50); the
hand axe as the strongest one-hander at mastery (the axes damage list); mithril weapons' tempo
from item level 20.

## 16. Choices made along the way

- **Tiers named for handling, not for skills** (§4): skills mix heft.
- **Hand-set costs, banded**, not a weight formula across weapons; weight decides only the material's swing (§4).
- **Great band 1300–1400**, not 1450–1500: §12's value-0 numbers.
- **Material by weight, 30 % share, ±15 %, may cross the band** (§4): no new per-material
  number; clamping to the band would give the great weapons nothing.
- **Shield slow = bulk + 2 %/kg, eased by a percent** (§8), not points off: the ease scales with
  the shield.
- **Launchers standard, throws 900, fists quick, kicks 1000** (§5).
- **Additive pool capped at 50** replaces the multiplied Celerity cap (§7).
- **Shield slow not on bashes or two shields** (§8): no double counting.
- **Twin Blades drives m**, per-hand skill speed inside it (§9); no counterweight to 0.5.
- **No new talents**; Iron grip and Thrower kept in the pool (§10).
- **Creature type `attack_cost` stays an override**; armed types swept in slice 5 (§11).
