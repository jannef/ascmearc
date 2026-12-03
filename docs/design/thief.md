# Ascmearc — The thief and the sneak attack: a multiplier for everyone

Design document for the owner's review (#2562, 2026-12-03), written against `origin/main` at
52cf4909d and revised to the owner's review of the first draft (#2562, 2026-12-03: approved with
its defaults except seven points, all applied here), then to the owner's later rulings the same
day: **Feint reworked** (a rider for anyone trained in Bluff; the thief and the bard get the same
flat bonus; the active Feint ability retired for everyone; Bluff's access narrowed), **Skulk**
gives +2 Quiet as well as +2 Hide, and Lurk's free blow stays **at most one a turn** ("can't
murder multiple enemies"). Nothing here is built; §10 cuts it into slices. It builds on the stealth design
(#2552, draft PR #2553, `docs/design/stealth.md` on `design-stealth-2552`): noticing per pair,
every turn; hearing by the same check; the four stats Hide, Quiet, Notice, Listen; stillness;
the passive Lurk with its one free blow a turn. Where this design says **unaware**, it means
that design's "has not noticed the attacker, or cannot see it now". It replaces the sneak-attack
half of `surprise-and-sneak-attacks.md` (built: `spec/10-combat.md` "Surprise and sneak attacks",
`docs/dev/surprise.md`) and the openings (`docs/dev/openings.md`). Every number below is data and
hidden in the game; the wiki states it.

**The owner's report** (2026-12-03): *"we need to rework entire thief. it just does not work.
and sneak attack."* Sneak attack is no longer the thief's: *"much better roguelike design"*.

## Contents

1. Summary
2. The rule: ×2 against the unaware
3. Where the multiplier grows: everyone's sources and the thief's
4. The thief: better stealth, Lurk, the feint, the skills
5. What the numbers give
6. What replaces openings and Exploit in the thief's play
7. The talents and abilities the issue names
8. Everything that is retired, and where it was used
9. Data, wiki, docs
10. Build slices
11. Decided, and what is still open

## 1. Summary

**Sneak attack is everyone's.** Any actor, the player of any class and every creature, deals
×2 damage with any weapon on a target unaware of it. Everyone can grow that multiplier: dagger
and short-blade skill ranks, and one general talent anyone may pick. **The thief's edge is not
exclusivity, and no rule makes a foe count as unaware for the thief alone** (the owner). It is
**better stealth** (it is unseen more often, so its blows are sneak attacks more often), the
passive **Lurk**, **a large skill set**, two steps of multiplier of its own (levels 32 and
60), and a practised **feint**: the feint is everyone's who is trained in Bluff, a free rider on
weapon attacks that now and then leaves the foe Staggered, and the thief and the bard are
better at it.

| Piece | Today | Proposed |
|---|---|---|
| What a sneak attack adds | Sneak dice (the Sneak attack skill's d6s, Ambusher, Improved sneak attack), after Protection, never doubled by a critical | **×2 damage**, any weapon, anyone; before Protection, which applies once; **criticals stack**: N × crit × sneak |
| Who has it | Whoever trains Sneak attack (thieves, some drow, eight creatures), plus two talents | **Everyone** |
| When | Target unaware, Surprised, or Stunned | Target **unaware** of the attacker, or **Stunned**: the same for everyone |
| Spells and multi-attacks | The dice on attack spells within 6 cells; one blow of a sequence | Attack spells **exactly as shots**; **every blow** of a two-weapon attack or a flurry |
| Defence | The surprising blow and Surprised are flat-footed | The sneak attack is **flat-footed** (no Dexterity, no Dodge) |
| No vitals | No critical confirmed, no sneak dice | **−1 to the sneak multiplier and to the critical multiplier**, never below ×1 |
| After the blow | Initiative check; failed, Surprised (flat-footed, slow next action) | The target is **aware**. No check, no Surprised |
| Growing it | More dice from the skill (5d6 at 100), Ambusher 1d6, Improved sneak attack 2d6 | **+1 steps**: daggers at ranks 3 and 8, short blades at rank 6, Ambusher (any class, Stealth 50), Improved sneak attack (thief 32), Master thief (thief 60). **No cap**: today's sources reach ×3 for anyone, ×4 short blades, ×5 daggers, ×7 the thief with daggers (§3) |
| The thief's repeated blows | Openings built by sneak attacks and feints, spent by Exploit and Thrown exploit; Low blow stuns | **Retired.** The thief gets back to unseen (Skulk, Lurk, Vanishing act) (§4, §6) |
| The feint | An action (the abilities menu's Feint) for anyone trained in Bluff: the foe Surprised | **A free rider** on each weapon attack action of anyone trained in Bluff: rarely, the foe is Staggered, nothing else; the thief and the bard +4 to it (Practised feint, level 12). The action is **retired for everyone** (§4.2) |
| Bluff | Bard, merchant, aristocrat, half-elf; optional for thief and witch; two backgrounds | **Always**: bard, thief, aristocrat. **Optional** at creation: merchant, witch, half-elf. **No background** gives it (§4.2) |
| Initiative | The Initiative skill; Wary, Cool head, Hair trigger | **Retired** (the owner's decision on #2562) |

## 2. The rule: ×2 against the unaware

The owner's decisions (#2562 "Decided" and the review), made exact:

- **When.** An attack that rolls to hit (a blow at any reach; a shot or a throw within `[sneak]
  missile_reach` cells, 6, Long reach's +3 kept) on a target that is **unaware** of the
  attacker, or **Stunned**, is a **sneak attack**. **An attack spell is a sneak attack by exactly
  the rules of a shot** (the owner): the same reach, the same unaware, the same multiplier, the
  same no-vitals step; nothing of its own. Unaware is the stealth design's "has not
  noticed the attacker, or cannot see it now" (asleep, a mimic in disguise, invisible to it, in
  the dark beyond its darkvision, never noticed). Open to everyone, any weapon, creatures too.
- **How much.** Its damage is multiplied by the attacker's **sneak multiplier**, 2 by default
  (`[sneak] multiplier = 2`). The multiplier works as a critical does: the damage (dice, Strength,
  rank, magic, and riders) is **rolled that many times and added**, and Protection comes off
  **once**, after.
- **Criticals stack.** A confirmed critical on a sneak attack rolls the damage crit × sneak
  times: a dagger's ×2 critical on a ×2 sneak attack is 4 rolls.
- **No vitals.** Against a target without vitals (the `no_vitals` tags elemental, skeleton,
  spirit, construct; the incorporeal; animated objects; `vitals = false`): the sneak multiplier
  **−1** and the critical multiplier **−1**, each never below ×1 (`[sneak] no_vitals_less = 1`).
  So ×2 sneak and ×2 crit do nothing to a skeleton (as today), but a ×3 crit is ×2, and a ×6
  sneak is ×5. A threat on such a target is still confirmed (a ×2 weapon gains nothing by it).
  "It has no vital spot." is said when a sure critical (Vital strike) comes to ×1.
- **Flat-footed.** The sneak attack is rolled without the target's Dexterity and Dodge.
- **Then aware.** The target takes the one attack and is aware of the attacker afterwards (the
  stealth design's "being struck reveals the attacker"). **No initiative check, no Surprised.**
- **Every blow of a multi-attack** (the owner: the reward for giving up a shield's Defence and
  Protection): both hands of a two-weapon attack, and every blow of a single action that strikes
  several times (a flurry), each take the full multiplier, each rolled and soaked on its own. The
  target is aware after the whole sequence, not after its first blow.
- **No cap** (the owner): the multiplier is the sum of its sources (§3), the critical's is the
  weapon's, and nothing in data or code limits either or their product.
- **Stunned** counts as unaware for everyone: a flask of thunder, Thunderclap, Flare, Malison,
  the ascetic's Stunning strike all set up a sneak attack for whoever strikes next. It is the
  only state that counts so; nothing counts as unaware for one class only (the owner), and
  **Staggered does not count**.
- **The messages** stay as they are, vague: "You hit the sleeping kobold.", "You hit the
  unsuspecting kobold." (an unaware target), "You miss the stunned kobold.". "You keep your wits
  about you.", "The kobold whirls to face you." and "You are taken by surprise!" go. No number.

What does not change: noticing, hearing, stillness, the passive Lurk (all the stealth design's);
Long reach; the Sonneles' Nightside power (its "finds it flat-footed with the sneak dice" reads
"counts as unaware": ×M); the Eorðfæst's "never caught flat-footed" (a planted bearer still takes
the ×M, but keeps Dexterity and Dodge); Stalker's eye and Many-eyed's `sees_unaware`.

## 3. Where the multiplier grows: everyone's sources and the thief's

The owner's starting point: daggers two steps, short blades one. Few sources, each **+1** to the
multiplier, all in data:

| Source | Who | Where | Step |
|---|---|---|---|
| Everyone | any actor | `surprise.toml` `[sneak] multiplier` | ×2 |
| **Daggers and knives**, rank 3 | anyone who trains daggers | `weapon_skills.toml`, a new per-rank list `sneak` | +1 |
| **Daggers and knives**, rank 8 | as above | same list | +1 |
| **Short blades**, rank 6 | anyone who trains short blades | same list | +1 |
| **Ambusher** (Shadow tree; needs **Stealth 50** (the owner; 30 today), level 9) | any class | `talents/ambusher.toml`: `{ kind = "sneak_step", value = 1 }` for 1d6 | +1 |
| **Improved sneak attack** (thief, level 32) | the thief | `talents/improved_sneak_attack.toml`: `sneak_step` 1 | +1 |
| **Master thief** (thief, level 60) | the thief | `talents/master_thief.toml`: `sneak_step` 1 | +1 |
| A creature's own | a few creatures | `sneak = N` in its file (§8.4) | +N |

```toml
# weapon_skills.toml: added to the sneak multiplier of attacks with the skill, ranks 0 to 10
# daggers:      sneak = [0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2]
# short_blades: sneak = [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1]
```

The step comes from the **skill of the attack**: a dagger thrown uses the Thrown skill and gets
no dagger step; the stiletto is a dagger, the short sword a short blade. Rank 3 comes after a
few fights (190 marks); rank 6 about level 10 and rank 8 about level 25 for one who fights the
creatures of their level (the curve's own targets, `weapon_skills.toml` `[marks]`). Ambusher's
Stealth 50 comes to a thief at about level 15 (Stealth is known for: 2d6+10 at level 1, about 60
at level 20), so its level-16 bonus pick can be Ambusher; to anyone else much later, if ever.

**No cap** (the owner): there is no `most`, and no code limits the multiplier. The ceiling is
the sum of the sources a player can stack; a source added later raises it.

**What each can reach** (the sneak multiplier; on a sneak critical the damage is rolled
crit × sneak times):

| Who | Without Ambusher | With Ambusher | Sneak critical at best |
|---|---|---|---|
| Anyone, any weapon | ×2 | ×3 | ×3 crit (a great axe): 9 rolls |
| A short-blade user from rank 6 | ×3 | ×4 | ×2 crit: 8 rolls |
| A dagger user from rank 3 / from rank 8 | ×3 / ×4 | ×4 / ×5 | ×2 crit: 10 rolls |
| **The thief** with daggers, rank 8, from level 32 / from 60 | ×5 / ×6 | **×6 / ×7** | ×2 crit: **12 / 14 rolls**, on each blow of a two-dagger attack |
| The thief with any other weapon, from level 32 / from 60 | ×3 / ×4 | ×4 / ×5 | ×3 crit: 12 / 15 rolls |

So a warrior who sneaks up with a great axe gets ×2 (×6 on a sneak critical); a ranger with
Ambusher and daggers rank 8 reaches ×5; the thief has one more step at 32 and another at 60, and
is unseen more often than anyone to use them (§4).

## 4. The thief: better stealth, Lurk, the feint, the skills

### 4.1 The thief's edge: unseen more often, and Lurk

No situation counts as unaware for the thief alone (the owner: Dirty fighting, Backstab, and
Master thief's list are dropped). The thief's blows are sneak attacks more often because the
thief is better at not being noticed (the stealth design's checks, per pair, every turn), and
better at getting back to it.

- **Stealth, known for** (2d6+10 at level 1): the stealth design's `hide` and `quiet` are steep
  early (+12 at Stealth 15), so the level-1 thief is already the class that arrives unnoticed.
- **Skulk** (level 1, new): **+2 Hide and +2 Quiet**, always (the owner: "Skulk" names moving
  stealthily in general, so both senses fit the name; the one talent that touches both, by the
  owner's word). Each half is the stealth design's Shadow-wise and Light step in size, and stacks
  with them. Its Hide moves the stealth design's level-1 odds as Shadow-wise does (§9.3 there):
  arriving beside a goblin unnoticed in the dark from 47 % to 69 %, in a lit room from 5 % to
  17 %. Its Quiet moves the level-1 thief's hearing row (the stealth design §5.2: Stealth 17,
  Dexterity +1, Quiet +12 → +14; a step, straight, no doors):

  | A level-1 thief's step heard by | 1 cell | 3 cells | 5 cells |
  |---|---|---|---|
  | Goblin (Willpower + Listen −1) | 46 % → **31 %** | 19 % → **10 %** | 4 % → **0.7 %** |
  | Kobold (−3) | 31 % → **19 %** | 10 % → **4 %** | 0.7 % → **0** |
  | Skeleton (+6) | 90 % (25 % loud) → **81 % (15 %)** | 69 % (7 %) → **54 % (2 %)** | 38 % → **25 %** |

  (Heard loud, the exact cell, stays under 1 % against the goblin and the kobold.)
- **Lurk** (level 6, passive: the stealth design §9.4): +4 Hide more on a wait turn (+6 with
  everyone's stillness), and the free blow, a sneak attack, at a hostile that steps beside the
  waiting thief unnoticed, **at most one a turn** (the owner: "can't murder multiple enemies";
  no talent lifts it).
- **Vanishing act** (level 40, unchanged): a sneak attack that kills leaves the thief
  Light-footed, so the step back into the dark is free.
- **Silent tread** (level 50, the stealth design's rename): +4 Quiet; unburdened, silent steps.
- **Master thief** (level 60, reworked): sneak attacks threaten a critical 2 lower (never below
  3), as now, and **+1 to the sneak multiplier** (`sneak_step` 1, Improved sneak attack's kind:
  one more line of data, no new rule). The capstone is the class's one thing grown once more:
  the opener. Lurk's free blow stays one a turn.

### 4.2 The feint: a rider for anyone trained in Bluff

The owner's rework (#2562, 2026-12-03, superseding the thief-only rider of the last draft): one
feint mechanic, a free rider on weapon attacks for **anyone trained in Bluff**, that very seldom
leaves the foe **Staggered** and does nothing else. The thief and the bard are better at it by
the same flat bonus. The active Feint (the abilities menu's) is **retired for everyone**.

**The rule.**

- **Who.** Any actor **trained in Bluff** (the skill with the `feint` benefit). Untrained: no
  roll at all, and nothing to say. The player of any class and race that has Bluff (below);
  creatures have none today, so the rider is in practice the player's.
- **When.** Once per **weapon attack action**, at its target: a blow with a wielded weapon at
  any reach, however many blows the action strikes (two weapons or a flurry feint once), whether
  they hit or not, at no cost in time. This design's reading: shots, throws, and spells do not
  feint (a feint is a feigned move in reach); unarmed blows do (the ascetic's fists are its
  weapons).
- **At whom.** A hostile **with a mind**: a **mindless** target is immune (no roll, no message).
  "Mindless" is the planned separate `mindless` flag (the code review's finding: `has_vitals`
  stands in for "has a mind" today, in the feint, Roar, and War cry). **This design uses that
  flag**; if the rider is built before the flag lands, it reads `Content::has_vitals` as today's
  feint does, and moves to the flag with the rest.
- **The roll.** The **attacker** rolls a check (`check::check`: 2d12, a natural 2 never makes it,
  a natural 24 always does): **2d12 + Bluff's `feint` benefit + the `feint` talent bonus ≥
  `difficulty` + the target's Willpower** (its Willpower check modifier: the Willpower modifier
  and its talents' Willpower checks, as today's feint and nerve checks read it). One keyed draw
  pair, `feint/<attacker>/<target>`. Presence no longer counts (the owner's formula names only
  Bluff and Willpower).
- **Made:** the target is **Staggered** (`status/410-staggered.toml`: its next action costs half
  again as much; a new dose refreshes, so one slowed action at a time), given after the action's
  blows. "The kobold falls for it." when the player sees it (today's line, kept). **Failed:**
  nothing, and nothing said (a "not fooled" line on most blows would only be noise).
- **Nothing else**: Staggered does not count as unaware, and gives no flat-footed, no to-hit, no
  damage.
- **Training.** Bluff is marked by **each feint roll**, made or not: `{ on = "feint", chance =
  10 }` in `skills/bluff.toml` (today 50 on each feint action; one in ten now, since the roll
  comes with every attack action), beside `talk_past` at 100 as now.

**The numbers** (all data):

| What | Where | Value |
|---|---|---|
| Base difficulty | `rules/feint.toml` `difficulty` | **23** (today 10, against the foe's roll) |
| Bluff's bonus | `skills/bluff.toml`, the `feint` benefit's curve | **+3 at 100, +5 at 200**, rounded down (0 to 33, 1 at 34, 2 at 67, 4 at 150) |
| The thief's and the bard's bonus | `talents/practised_feint.toml`, `{ kind = "feint", value = 4 }` | **+4** |
| The status | `rules/feint.toml` `status` | `"staggered"` (today `"surprised"`) |

Bluff's `feint` curve today (+8 at 100, +12 at 200) also sets the difficulty of talking past an
overworld party. That use keeps today's numbers under a benefit of its own, `talk_past`, so the
feint's small curve does not weaken it.

**The odds per attack action** (the chance the foe is Staggered; a natural 24 makes any feint, so
nothing is below 0.7 %). Bluff: fresh is a new character's (the thief's and the aristocrat's
2d4+4, the bard's 2d6+10: all +0), mid 60 (+1), high 150 (+4). Willpower: low is a score of 10
(+0: a goblin, an orc), mid 18 (+4: the middle of the creatures that state one), high 30 (+10: a
lich, a balor).

| Attacker (bonus) | Low Willpower | Mid Willpower | High Willpower |
|---|---:|---:|---:|
| Fresh Bluff (+0) | 2.1 % | 0.7 % | 0.7 % |
| Mid Bluff (+1) | 4.2 % | 0.7 % | 0.7 % |
| High Bluff (+4) | 14.6 % | 2.1 % | 0.7 % |
| Thief or bard, Practised feint, fresh Bluff (+4) | 14.6 % | 2.1 % | 0.7 % |
| Thief or bard, Practised feint, mid Bluff (+5) | 19.4 % | 4.2 % | 0.7 % |
| Thief or bard, Practised feint, high Bluff (+8) | 38.2 % | **14.6 %** | 0.7 % |

So a freshly trained feint is the owner's 1–3 % (against the weak-willed and the middling), and a
high-Bluff thief's 10–15 % against the middle of the creatures; the weak-willed fall for it more
often, and the strong-willed only on a natural 24. 2d12 is steep at its tail (one point is 1.4 to
4 percentage points there), so the base is the one number to tune: 24 takes every cell one row
down (the high-Bluff thief 10.4 % at mid Willpower), 22 one row up.

**Bluff access** (the owner):

| Who | Today | Proposed |
|---|---|---|
| Bard | 2d6+10, known for | unchanged: **always** |
| Thief | optional, 30 %, 2d4 | **always**: 2d4+4 (trained, not known for) |
| Aristocrat | 2d4+4 | unchanged: **always** |
| Merchant | 2d6+10, known for | **optional**: 40 %, 2d4; leaves known for (Appraise and Negotiation stay) |
| Witch | optional, 25 %, 2d4 | unchanged: **optional** |
| Half-elf (race) | always, 1d4+2 | **optional**: 40 %, 1d4+2 (`optional_skills`); Spot 1d4+2 stays |
| Childhood "house games" (drow) | Bluff 2d4 | **Spot 2d4** ("whom to watch") |
| Youth "bad company" | Bluff 1d4, alignment −25 | **Appraise 1d4** ("which purses were worth the trouble"), alignment −25 |

The two background lines keep their text and tags; the skill they gave becomes the one their
text already names (this design's choice: the owner said only that Bluff leaves them). The 40 %
for the merchant and the half-elf is this design's choice (the thief's old optional was 30 %, the
witch's is 25 %).

### 4.3 The level table (1–60)

| Level | Today | Proposed |
|---:|---|---|
| 1 | Sneak attack (openings; +2 initiative difficulty); Exploit | **Skulk**: +2 Hide, +2 Quiet (§4.1) |
| 6 | Lurk (an ability) | **Lurk** (passive: the stealth design §9.4) |
| 12 | Low blow | **Practised feint**: +4 to the feint rider (§4.2; the bard gets the same talent at its level 12) |
| 18 | Evasion; Thrown exploit | Evasion |
| 25 | Pack mule; Porter | Pack mule; Porter (unchanged) |
| 32 | Improved sneak attack (+2d6; exploit +1d6 an opening) | **Improved sneak attack**: +1 to the sneak multiplier |
| 40 | Vanishing act | Vanishing act (unchanged: a sneak attack that kills leaves you Light-footed) |
| 50 | Hide in plain sight | **Silent tread** (the stealth design's rename: +4 Quiet, silent unburdened) |
| 60 | Master thief (exploit threat and sure critical) | **Master thief**: sneak threat −2 (kept); +1 to the sneak multiplier (§4.1). Lurk's free blow stays one a turn |

Bonus talents unchanged (levels 4, 10, 16, 22, 28, 34, 46, 58; Shadow, Finesse, Delver): the
level-16 pick can be Ambusher (Stealth 50 by then), and level 4 or 10 Shadow-wise (+2 Hide more).
So a thief with daggers has ×2 at the start, ×3 from rank 3 (a few fights in), ×4 with Ambusher
from level 16, ×5 at rank 8 (about 25), ×6 from 32, and ×7 from 60. The feint rider is the
thief's from level 1 (Bluff is always trained now), at +0 until Practised feint at 12.

### 4.4 The skills

The thief loses Sneak attack (2d6+10, known for) and Initiative (2d4+4). The owner: only the
thief's gap is filled, and Spot and Listen fill it from the start (the owner, on the review): the
stealth design's Notice and Listen, so the thief is the class that sees and hears the hidden.
Bluff becomes always trained (the owner's Bluff access, §4.2), so every thief feints:

| Skill | Today | Proposed |
|---|---|---|
| Sneak attack | 2d6+10, known for | **gone** |
| Initiative | 2d4+4 | **gone** |
| Spot (Notice) | 2d4+4 | **2d6+10, known for** |
| Listen | optional, 30 % 2d4 | **2d4+4, trained** |
| Open lock, Steal, Stealth, Tumble, Detect traps, Disable device | 2d6+10, known for | unchanged |
| Appraise, Negotiation, Escape artist | 2d4+4 | unchanged |
| Search | 2d6+4 | unchanged |
| Bluff | optional, 30 % 2d4 | **2d4+4, trained** |
| Optional: Balance 20 % | Balance 20 %, Bluff 30 %, Listen 30 % | Balance only (Bluff and Listen leave the list) |

Thirteen trained skills (Sneak attack and Initiative out, Listen and Bluff in), seven known for,
as now: still the widest set of any class. Weapon
skills unchanged (daggers 2, thrown 1; Twin Blades or Duelist).

## 5. What the numbers give

**How these were computed.** Average damage of one hit, from the dice exactly; Protection's
average soak (`protection.md`: between half, rounded up, and all) taken once after the
multiplier, on each blow; foes from the generated creature tables (hit points, Protection). The
blow N is a thief's dagger: level 1, 1d4 (2.5); level 20, 1d4 + Strength 1 + daggers rank 6's 2 +
Sharp 2 (7.5); level 40, 1d4 + 2 + rank 8's 3 + Sharp 5 (12.5); level 60, 1d4 + 3 + rank 10's 5 +
Sharp 7 (17.5). Today's sneak dice are an estimate of a thief's Sneak attack skill (17 at level 1,
about 60 at 20, 110 at 40, 160 at 60: 1d6, 3d6, 5d6, 6d6) plus Improved sneak attack's 2d6 from 32
and Ambusher's 1d6 from 10. The proposed thief has Ambusher from level 16 (Stealth 50), and the
dagger ranks above: ×4 at 20, ×6 from 32, ×7 from 60 (Master thief). No cap applies: the thief's
×7 is the sum of its sources, not a ceiling.

Each cell is **a hit / a confirmed critical** (dagger crit ×2). The last column is a two-dagger
attack whose two blows both hit (the owner: every blow of a multi-attack takes the multiplier),
both plain hits, taking the off hand's dagger as the main hand's (today's off-hand rules may take
a point or two off it); one critical among them adds the difference of the critical's cell.

| Level, foe (hit points, Protection) | No sneak | Today's thief | ×2 (anyone) | ×3 (Ambusher) | ×5 (dagger user, Ambusher) | **Thief** | **Thief, two daggers** |
|---|---|---|---|---|---|---|---|
| 1, goblin (6, 0) | 2.5 / 5 | 6 / 8.5 | 5 / 10 | — | — | ×2: **5 / 10** (×3 from dagger rank 3: 7.5 / 15) | **10** |
| 1, skeleton (11, 0; no vitals) | 2.5 / 2.5 | 2.5 / 2.5 | 2.5 / 2.5 | — | — | ×2 → ×1: **2.5 / 2.5** | **5** |
| 20, orc war chief (70, 0) | 7.5 / 15 | 21.5 / 29 | 15 / 30 | 22.5 / 45 | — | ×4: **30 / 60** | **60** |
| 20, revenant (73, 1) | 6.5 / 14 | 20.5 / 28 | 14 / 29 | 21.5 / 44 | — | ×4: **29 / 59** | **58** |
| 40, marilith (128, 6) | 8 / 20.5 | 36 / 48.5 | 20.5 / 45.5 | 33 / 70.5 | 58 / 120.5 | ×6: **70.5 / 145.5** | **141** |
| 40, bone colossus (291, 6; no vitals) | 8 / 8 | 8 / 8 | 8 / 8 | 20.5 / 20.5 | 45.5 / 45.5 | ×6 → ×5: **58 / 58** | **116** |
| 60, dread lord (184, 0) | 17.5 / 35 | 49 / 66.5 | 35 / 70 | 52.5 / 105 | 87.5 / 175 | ×7: **122.5 / 245** | **245** |
| 60, elder vampire (106, 6) | 13 / 30.5 | 44.5 / 62 | 30.5 / 65.5 | 48 / 100.5 | 83 / 170.5 | ×7: **118 / 240.5** | **236** |
| 60, balor (457, 10) | 10 / 27.5 | 41.5 / 59 | 27.5 / 62.5 | 45 / 97.5 | 80 / 167.5 | ×7: **115 / 237.5** | **230** |

**The totals reachable**, with no cap: the level-60 thief's best single blow is a ×7 sneak
critical, 14 rolls (dread lord 245, balor 237.5); its best attack is two of them, 28 rolls (about
490 on the dread lord, 475 on the balor): all three die to it, the balor (457) barely. Both crits
on one attack is rare (each blow threatens on 31 % of its rolls at 60, before confirmation); one
hit and one critical (dread lord 367.5, balor 352.5) is the commoner big opener. At 40 to 59 the
thief is at ×6 (marilith row).

What it says:

- **Level 1**: ×2 is a little below today's 1d6 on a 1d4 dagger (5 against 6); the dagger's first
  step at rank 3, a few fights in, makes it 7.5, and two daggers that both hit kill a goblin
  outright. What changes most at level 1 is that the opener happens at all (the stealth design
  §8), more often with Skulk's +2 Hide and +2 Quiet (§4.1).
- **Level 20**: the thief's sneak hit is about 1.4 times today's, its sneak critical twice
  today's, and a two-dagger opener nearly kills an orc war chief. A plain fighter's ×2 opener is
  about today's thief without a critical.
- **Level 40 to 60**: the thief's sneak hit is about twice today's (two and a half at 60), a
  sneak critical three to four times:
  a sneak critical kills a marilith or an elder vampire, takes most of a dread lord, and
  Protection stops mattering much (it comes off once a blow). The multiplier scales with the
  weapon's magic and rank, where dice fell behind.
- **No vitals**: today nothing; now a ×3 or better attacker still gets a real blow (the owner's
  −1), so the thief is not helpless in a crypt.
- A sneak critical is common for the thief: a dagger at rank 8 threatens on 18–24 (19.4 % of
  rolls), Master thief's −2 on 16–24 (31 %), before confirmation.
- **After the opener** the foe is aware and the thief's blows are plain (Staggered does not
  count): the thief's damage is in the first attack and in getting back to unseen (§6), which is
  the point of a stealth class.

## 6. What replaces openings and Exploit in the thief's play

Today the thief's fight was: one sneak attack (if any), then openings built and spent on one big
Exploit, a combo-point loop the owner calls "too much like a WoW rogue". Under this design the
thief's loop is **to be unseen again**, by stealth, not a meter:

1. **The opener**, from hiding (the stealth design: dark, still, Skulk, Lurk's free blow): ×M,
   flat-footed, every blow of a two-dagger attack.
2. **Now and then, a stagger**: every weapon attack the thief makes feints (§4.2), seldom
   fooling anyone (2 % to 15 % against the middle of the creatures); a staggered foe acts slower,
   which gives the thief the turn to step away. A bonus, not a plan.
3. **Stun it**: a flask of thunder, Thunderclap, Flare: everyone's sneak attack, the thief's ×M.
4. **Vanish and come back**: break sight, drink invisibility, or step into the dark; once the
   foe has lost the thief (the stealth design's forgetting) the next blow is an opener again.
   Vanishing act's Light-footed after a sneak kill makes the step away free.
5. **Wait for it**: Lurk's +6 Hide on a wait turn, and its free sneak blow at what steps beside,
   one a turn.

No pool, no mark, no ability to press: the abilities menu (`a`) loses Exploit, Thrown exploit,
and Feint, and the thief's tools are the dark, throwables, and patience.

## 7. The talents and abilities the issue names

| Name | Who | Today | Becomes |
|---|---|---|---|
| **Ambusher** | Shadow pick (Stealth 30, level 9) | +1d6 sneak dice | **+1 to the sneak multiplier**, any class: the general-tree source; needs **Stealth 50** (the owner) |
| **Vanishing act** | thief 40 | a sneak attack that kills: Light-footed | unchanged |
| **Master thief** | thief 60 | sneak threat −2; exploit threat −4 an opening, sure critical at 5 | sneak threat −2 kept; **+1 to the sneak multiplier** (§4.1); the exploit parts go. Lurk's free blow stays one a turn (the owner) |
| **Skulk** (new) | thief 1 | — | +2 Hide, +2 Quiet (§4.1) |
| **Feint** (Bluff's ability) | anyone trained in Bluff | an action: the foe Surprised | **retired** as an ability for everyone; the feint is a rider on weapon attacks for anyone trained in Bluff (§4.2) |
| **Practised feint** (new) | thief 12, bard 12 | — | +4 to the feint rider (§4.2) |
| **Improved sneak attack** | thief 32 | +2d6; exploit +1d6 an opening | **+1 to the sneak multiplier**; the exploit part goes |
| **Knife in the dark** | daggers rank 5 | a dagger sneak attack that hits: Bleeding 1 | unchanged (it now fires for anyone's dagger sneak attack) |
| **Hunter's shot** | Marksman style rank 6 | a shot sneak attack that hits: Pinned 1d2 | unchanged |
| **Vital strike** | blades rank 9 | a sure critical; on no vitals a plain blow | unchanged; on no vitals its critical is ×(crit − 1): a ×2 weapon's is a plain blow ("It has no vital spot."), a ×3 one's ×2 |
| **Lurk** | thief 6 | the stealth design's passive Lurk | its free blow is a sneak attack under §2: ×M, flat-footed, **no initiative check** |
| **Stalker's eye** | ranger 2 | sees who has not noticed you | unchanged |
| **Wary, Cool head, Hair trigger** | Delver, Grit, Finesse picks | initiative bonus; no slowed action when Surprised; a startled blow | **cut** (the owner's decision on #2562) |
| **Patient blade** | Shadow pick, thief 32 | openings fade slower, two on a mark kill | **cut** (nothing left to act on) |

## 8. Everything that is retired, and where it was used

Every id removed is gone, with no alias: saves are pinned to the game version
(`docs/dev/merging.md` "The save format: pinned to the version"): **saves change** (resources and
statuses are numbered by file order, and the openings resource and the Surprised status leave).

### 8.1 Data

| File | Change |
|---|---|
| `skills/sneak_attack.toml` | deleted |
| `skills/initiative.toml` | deleted |
| `status/780-surprised.toml` | deleted |
| `talents/sneak_attack.toml`, `exploit.toml`, `thrown_exploit.toml`, `low_blow.toml`, `patient_blade.toml`, `wary.toml`, `cool_head.toml`, `hair_trigger.toml` | deleted |
| `talents/skulk.toml`, `talents/practised_feint.toml` | new (§4.1, §4.2) |
| `talents/improved_sneak_attack.toml`, `master_thief.toml`, `ambusher.toml` | new effects and descriptions (§7); Ambusher's `needs` Stealth 50 |
| `talents/README.toml` | effect kinds out: `grants_resource` for openings only by use, `surprise_difficulty`, `initiative_bonus`, `surprise_ease`, `startled_blow`, `exploit`, `exploit_dice`, `exploit_status`, `exploit_to_hit`, `exploit_threat`, `thrown_exploit`, `ambush` (dice); in: `sneak_step` (Ambusher, Improved sneak attack, Master thief), `feint` (Practised feint's bonus to the rider); `hide` and `quiet` (the stealth design's) for Skulk; `ambush_threat` stays |
| `talents/jack_of_all_trades.toml` | `except = ["sneak_attack"]` goes (nothing to except) |
| `resources.toml` | the `openings` resource goes; the `marked` field and the `sneak_attack`, `feint`, `mark_kill` build events go (no other holder) |
| `affixes/of_guile.toml` | deleted (openings' maximum) |
| `crystals.toml` | the `openings` family and its place in the two category lists go |
| `uniques/fambles.toml` | `opening = true` goes from its power (pilfering stays) |
| `uniques/stampers.toml` | its Approach power: the first blow "counts as unaware" (×M); the "two openings" go |
| `uniques/faegerfot.toml` | "lost to being Surprised" becomes lost to a sneak attack landing on the wearer |
| `uniques/sonneles.toml`, `dierne.toml`, `eorthfaest.toml` | comments only (sneak dice → multiplier) |
| `surprise.toml` | `[surprise]` loses `status`, `difficulty`, `memory_turns` (moved by the stealth design); becomes `[sneak]`: `multiplier = 2`, `no_vitals_less = 1`, `missile_reach = 6` (shots, throws, and attack spells alike); no cap; `no_vitals` stays |
| `weapon_skills.toml` | `sneak` lists on daggers and short blades (§3); the header documents the field |
| `rules/feint.toml` | the rider's one home (§4.2): `difficulty = 23` (the base the attacker's roll must reach, plus the target's Willpower), `status = "staggered"` for `surprised`; its header rewritten (a rider for anyone trained in Bluff, not an action from the menu) |
| `actions.toml` | the `feint = 1000` action's time goes (the rider takes none) |
| `skills/bluff.toml` | the `feint` benefit's curve becomes `[[0, 0], [100, 3], [200, 5]]`; a new benefit `talk_past` takes today's `[[0, 0], [100, 8], [200, 12]]`; the mark `{ on = "feint", chance = 10 }` (from 50: each rider roll); its header: no Feint ability, the rider; description "Lying with a straight face, feinting, and talking your way past." stays |
| `skills/README.toml` | the `feint` effect (the rider's bonus; trained, you feint as you attack) and the `feint` mark (each feint roll); the new `talk_past` effect |
| `talents/still_mind.toml` | `"surprised"` leaves Stillness's list |
| `classes/08-thief.toml` | `skills`: `sneak_attack` and `initiative` out; `spot = "2d6+10"`, `listen = "2d4+4"`, `bluff = "2d4+4"` in. `known_for`: `sneak_attack` out, `spot` in. `optional_skills = { balance = { chance = 20, dice = "2d4" } }`. The level table (§4.3): `skulk` 1, `lurk` 6, `practised_feint` 12, `evasion` 18, `pack_mule` and `porter` 25, `improved_sneak_attack` 32, `vanishing_act` 40, `silent_tread` 50, `master_thief` 60. Its comments |
| `classes/02-bard.toml` | `{ level = 12, talent = "practised_feint" }` beside `fast_healer`; `initiative` leaves `skills` (below); Bluff unchanged (`2d6+10`, known for) |
| `classes/15-merchant.toml` | `bluff` leaves `skills` and `known_for` (`known_for = ["appraise", "negotiation"]`); `optional_skills` gains `bluff = { chance = 40, dice = "2d4" }` (alphabetical: first) |
| `classes/12-aristocrat.toml`, `10-witch.toml` | unchanged (Bluff `2d4+4` always; optional 25 %, `2d4`) |
| `classes/01-berserker.toml`, `02-bard.toml`, `05-ascetic.toml`, `07-ranger.toml`, `11-warrior.toml` | `initiative` leaves their skills ("others can suck it") |
| `background/03-childhood.toml` | `house_games` (drow): `{ skill = { bluff = "2d4" } }` → `{ skill = { spot = "2d4" } }`; text and tag `schemer` stay |
| `background/04-youth.toml` | the fateful fighter's `skill = { initiative = "2d4" }` goes (marks and stats stay); `bad_company`: `{ skill = { bluff = "1d4" } }` → `{ skill = { appraise = "1d4" } }`, `{ alignment = -25 }`, text and tag stay |
| `races.toml` | the drow's `optional_skills = { sneak_attack = ... }` goes (everyone sneaks now); the half-elf's `skills = { spot = "1d4+2" }` and `optional_skills = { bluff = { chance = 40, dice = "1d4+2" } }` |
| `stats.toml` | the `kept_wits` training use goes; `sneak_attack` (a sneak attack that hits, Dexterity 20 %) stays |
| `profane/many_eyed.toml` | `initiative_bonus 2` → `{ kind = "notice", value = 2 }` (eyes: a sight stat); description reworded |
| `profane/lead_footed.toml`, `profane/palsied.toml` | `initiative_bonus` goes; description loses "slower to act when a fight finds you unready" |
| `campaigns/ascmearc/data/profane/choosers_quickness.toml`, `hollow_of_the_night.toml` | `initiative_bonus` goes; description loses "act first" |
| creatures with `sneak_attack` / `initiative` skills: `barrow_spider`, `darkling`, `drow_assassin`, `drow_stalker`, `meenlock`, `quickling`, `redcap`, `sluagh`, `gatewarden`; campaign `attorcoppe`, `gnaegan`, `nihtscinna`, `nithdraca`, `waelcyrge` | both skills go; `spot` stays; §8.4 gives the few a `sneak` step |
| `creatures/README.toml` | the surprise skills' paragraph; the new `sneak` field; `vitals` reworded |
| `weapon_abilities/README.toml` | the `sneak_attack` trigger reworded (a sneak attack that hits) |
| `talents/systems/220-sneak_attack.toml` | stays (the system tag still names the rule) |

### 8.2 Language (English and Finnish)

English names and descriptions of data live in the data; Finnish in `assets/lang/fi/lexicon/`
(names) and `assets/lang/fi/data/` (descriptions, restamped with `cargo xtask lang --stamp fi`).

| What | English (goes or changes) | Finnish |
|---|---|---|
| Talents deleted: `sneak_attack`, `exploit`, `thrown_exploit`, `low_blow`, `patient_blade`, `wary`, `cool_head`, `hair_trigger` | their data files | `fi/lexicon/talent.toml` and `fi/data/talent.toml` entries deleted |
| Talents new: `skulk`, `practised_feint` | in their files (§9.1) | lexicon and data entries added (§9.1) |
| Talents changed: `ambusher`, `improved_sneak_attack`, `master_thief` | descriptions (§9.1) | `fi/data/talent.toml` rewritten and restamped |
| Skills `sneak_attack`, `initiative` | their files | `fi/lexicon/skill.toml`, `fi/data/skill.toml` deleted |
| Status `surprised` | its file (`name`, `start` "You are taken by surprise!", `end` "You recover your wits.") | `fi/lexicon/status.toml`, `status_seen.toml`, `fi/data/status.toml` deleted |
| Resource `openings` | `resources.toml` (`lacking` "you have no opening") | `fi/lexicon/resource.toml`, `fi/data/resources.toml` deleted |
| Abilities `exploit`, `thrown_exploit`, `feint` | — | `fi/lexicon/ability.toml` deleted (`feint = "Harhautus/39"` among them) |
| The feint action's lines: `en/messages/skills.toml` `feint_untrained`, `no_one_to_feint_at`, `no_mind`, `not_fooled` (and the comments naming a feint at `no_foe`); `en/messages/ability.toml` `no_target_fool`; `en/messages/words.toml` `doing_feint` | deleted; `falls_for_it` ("{who:The} falls for it.") **stays**, the rider's one line; `no_foe` stays (Intimidate's) | same in `fi/messages/skills.toml`, `ability.toml`, `words.toml` |
| Affix `of_guile`, crystal family `openings` | their data | `fi/lexicon/affix.toml`, `fi/lexicon/seal_family.toml` deleted |
| `en/messages/combat.toml` | `keep_wits`, `whirls` deleted | same in `fi/messages/combat.toml` |
| `en/messages/classes.toml` | `cannot_exploit_with`, `openings_in_guard`, `openings_in_guard_unseen`, `openings_lost`, `openings_lost_unseen`, `press_your_openings`, `strike_at_opening`, `tear_into_every_opening`, its `no_vital_spot` (the exploit's; combat's stays for Vital strike), and the header comment | same in `fi/messages/classes.toml` |
| `en/ui/target.toml` `prompt_exploit`; `en/ui/object_screen.toml` `empty_thrown_exploit`, `title_thrown_exploit`; `en/ui/look.toml` `your_mark` | deleted | same in `fi/ui/` |
| Uniques `fambles`, `stampers`, `faegerfot` | power phrases where they name openings or surprise | `fi/data/unique.toml` restamped |
| Profane gifts (five), the thief's class description if touched | descriptions | `fi/data/` restamped |
| Skill `bluff` | description unchanged | unchanged |

### 8.3 Code (for the build, not this PR)

| Goes | Where |
|---|---|
| Openings, the mark, Exploit, Thrown exploit | `world/classes/openings.rs`, `mark.rs` (and `openings_tests.rs`, `mark_tests.rs`, `world/combat/thrown_exploit_tests.rs`); `ability.rs`, `content/class.rs`, `world/classes/class_ability.rs`, `world/classes/thief.rs`, `world/combat/weapon_active.rs`, `item_list.rs`, `action/mod.rs` and `action/text.rs` (the `thrown_exploit` verb; `docs/dev/cli.md`), `world/turn/actor.rs`, `world/levels/travel.rs`, `world/allies/sic.rs`, `world/skills/gather.rs`, `world/combat/pilfer.rs`, `world/combat/approach.rs`, `world/character/resource.rs`, `content/resource.rs` (`marked`, three build events), `content/unique.rs`, `talent/resource.rs`; perception and dumps (`perception/own.rs`, `seen.rs`, `truth.rs`; `dump/actors.rs`, `character.rs`, `layer.rs`, `mod.rs`, `progress.rs`) |
| The initiative check, Surprised, Hair trigger's startled blow, Cool head | `world/combat/surprise.rs` (keeps `unaware`, the caught words, `FLAT_FOOTED`), `world/combat/free_blow.rs` (startled), `talent/offence.rs` (`startled_blow`), `talent/stealth.rs` (initiative, surprise ease, exploit), `content/surprise.rs`, `content/status.rs`, `content/feint.rs`, `content/access_rules.rs`, `content/stat_training.rs`, `world/skills/feint.rs`, `world/combat/gather.rs` (Fǣgerfōt), `world/magic/cast.rs` (the spell's check), `world/fixtures/trap.rs` (a hidden trap no longer surprises), `world/levels/encounter_area.rs` (an ambushed player: no check), `status.rs` |
| The feint action (all of it, for everyone) | `ability.rs` (`Ability::Feint`, its registry entry, id, name, and the `feint`-benefit grant), `action/mod.rs` and `action/text.rs` (`Action::Feint`, the `feint:DIR` verb; `docs/dev/cli.md`), `content/action.rs` (its time), `beside.rs` (the feint's target filter), `world/mod.rs` and `world/health/buff.rs` (where they name it), the client's abilities menu and targeting for it (`crates/ascmearc/src/ui/abilities_screen.rs`, `target.rs`) |
| The feint rider (new) | `world/skills/feint.rs` rewritten: the rider, called once from the weapon attack action (`world/combat/fight.rs`), the check by the attacker, Staggered on a make; `content/feint.rs` (`difficulty`, `status`); `skills.rs` (`Effect::TalkPast` split from `Effect::Feint`; `world/levels/talk_past.rs` and `world/creatures/parley.rs` read `TalkPast`); the talent kind `feint` (Practised feint); the mindless test (the planned flag, else `Content::has_vitals`, §4.2) |
| Sneak dice | `world/combat/ambush.rs` (`sneak_dice`, `ambushed` → the multiplier, applied as `crit` is in `combat.rs::resolve`: times = crit × sneak, each less one without vitals), `combat.rs` (`Target::no_criticals` → a multiplier reduction), `skills.rs` (`SneakDice`, `Surprise`, `Initiative`, `SurpriseEase`), `content/weapon_skill.rs` (the `sneak` list), `content/creature.rs` (`sneak`), `world/combat/nightside.rs` (reads "counts as unaware") |
| The client | `crates/ascmearc/src/ui/target.rs`, `object_screen.rs`, `screens.rs`, `mod.rs`, `input.rs`, `abilities_screen.rs`, `character_screen.rs` (the openings row, Surprised), `level_up_screen.rs`, `look.rs` ("your mark"), `skills_screen.rs`, `chargen_screen.rs`; snapshot cases `screen_snapshots/abilities.rs`, `pages.rs`, `shops.rs` |
| The wiki's generators | `xtask/src/wiki/surprise.rs` (the ladders and the initiative odds go; a multiplier table comes), `resources.rs` (the exploit ladder), `creatures.rs` (the creature surprise table), `skills.rs`, `talents/stealth.rs`, `talents/offence.rs`, `abilities.rs`, `class_guide.rs`, `encounters.rs`, `healing.rs`, `uniques.rs`, `talents.rs`, `mod.rs` |
| Tests that follow | `ambush_tests.rs`, `surprise_tests.rs`, `surprise_words_tests.rs`, `vitals_tests.rs`, `weapon_ability_tests.rs`, `stunning_strike_tests.rs`, `approach_tests.rs`, `pilfer_tests.rs`, `gather_tests.rs`, `feint_tests.rs`, `class_rogue_tests.rs`, `class_active_tests.rs`, `resource_talent_tests.rs`, `resource_tests.rs`, `talent_tests.rs`, `talent_wits_tests.rs`, `body_talent_tests.rs`, `stat_paths_tests.rs`, `ascetic_tests.rs`, `encounter_tests.rs`, `escape_tests.rs`, `retribution_tests.rs`, `organist_tests.rs`, `stair_followers_tests.rs`, `bestiary_tests.rs`, `den_tests.rs`, `mimic_tests.rs`, `content/tests.rs`, `magic/tests.rs`, `tests/action_fuzz.rs`; the dump snapshots (`showcase_*`) if they print openings |

### 8.4 Who used them, and what they get

| Who | Used | Gets |
|---|---|---|
| Thief | Sneak attack skill and talent, Exploit, Thrown exploit, Low blow, openings, Initiative | §4 |
| Berserker, bard, ascetic, ranger, warrior | the Initiative skill | nothing (the owner) |
| Anyone trained in Bluff (bard, merchant, aristocrat, half-elf, some thieves and witches, two backgrounds) | the Feint ability: Surprised, so flat-footed and sneak dice for the next blow | the ability is retired; the rider on weapon attacks (§4.2) |
| Bard | the Feint ability, as above | the rider, and Practised feint (+4) at 12 |
| Merchant, half-elf | Bluff always (the merchant's known for) | Bluff optional, 40 % (§4.2) |
| The house-games and bad-company backgrounds | Bluff 2d4, 1d4 | Spot 2d4, Appraise 1d4 (§4.2) |
| Drow (race) | an optional Sneak attack skill, 40 % | nothing: everyone sneaks |
| Any class | Ambusher; Wary, Cool head, Hair trigger | Ambusher's step; the three are cut |
| Creatures with sneak dice | barrow spider 1d6, darkling 2d6, meenlock 2d6, quickling 2d6, redcap 2d6, Āttorcoppe 2d6, drow stalker 4d6, sluagh 5d6, drow assassin 6d6 | everyone's ×2; **steps for the three that were the deadliest**: drow stalker `sneak = 1` (×3), sluagh `sneak = 1` (×3), drow assassin `sneak = 2` (×4) |
| Creatures with Initiative | the nine above and the gatewarden, Gnægan, Nihtscinna, Nīðdraca, Wælcyrge | nothing |
| Profane gifts | Many-eyed +2, Lead-footed −2, Palsied −4, the Chooser's quickness +6, Hollow of the night +4 initiative | Many-eyed +2 Notice; the rest lose that part |

A creature's multiplier is the same rule: `[sneak] multiplier` + its `sneak` + its weapon
skill's `sneak` at its rank. A barrow spider biting a player who has not noticed it does ×2.

## 9. Data, wiki, docs

### 9.1 The new and changed talents

| Id | Name | Effects | Description |
|---|---|---|---|
| `skulk` | Skulk | `hide` 2; `quiet` 2 | "You keep to the edges of things, where eyes slide past you and your steps go unheard." |
| `practised_feint` | Practised feint | `feint` 4 | "Your feints are well-practised lies: foes fall for them more often." |
| `improved_sneak_attack` | Improved sneak attack | `sneak_step` 1 | "Your blows on a foe caught unawares cut deeper still." |
| `master_thief` | Master thief | `sneak_step` 1; `ambush_threat` 2 | "Your blows on the unwary cut deeper yet, and find the telling spot more often." |
| `ambusher` | Ambusher | `sneak_step` 1; `needs` Stealth 50, level 9 | "Your blows and shots on a creature that has not seen you cut deeper." |

The Finnish, to be checked by the build (`cargo xtask lang --check --strict fi`; the names'
inflection classes from `cargo xtask lang --suggest fi`, then reviewed with `--forms`):

| Id | Name (`fi/lexicon/talent.toml`) | Description (`fi/data/talent.toml`) |
|---|---|---|
| `skulk` | Hiiviskely | "Pysyttelet asioiden laidoilla, missä katseet liukuvat ohitsesi eivätkä askeleesi kuulu." |
| `practised_feint` | Harjaantunut harhautus | "Harhautuksesi ovat hyvin harjoiteltuja valheita: viholliset lankeavat niihin useammin." |
| `improved_sneak_attack` | (unchanged) | "Iskusi pahaa-aavistamattomaan viholliseen uppoavat vielä syvemmälle." |
| `master_thief` | (unchanged) | "Iskusi pahaa-aavistamattomiin uppoavat yhä syvemmälle ja osuvat useammin arkaan kohtaan." |
| `ambusher` | (unchanged: Väijyjä) | unchanged, unless its English changes |

### 9.2 Wiki pages and tables

The wiki says plainly: **anyone can sneak attack**, and the thief is the one who finds the most
chances to.

| Page | Change |
|---|---|
| `surprise.md` → retitled **Sneak attacks** (`sneak-attacks.md`) | rewritten: the rule (§2) first, then the multiplier's sources (§3), no vitals, creatures; the initiative check, Surprised, "What the attack says" for the check go; worked example: a dagger sneak critical, rolls and Protection |
| `openings.md` | deleted; `SUMMARY.md` and `TERMS.md` rows go |
| `class-thief.md` | "How to play" rewritten (§6); the talents (§4) |
| `resources.md` | Openings leaves the lists; "sneak attack" builds nothing |
| `skill-uses.md` "Feinting" | rewritten: the rider (anyone trained in Bluff, once per weapon attack action, free, rarely Staggered, nothing else, the mindless immune), the odds table of §4.2, how Bluff trains (one feint roll in ten); the thief's openings paragraph goes; the generated `feinting.md` (`xtask/src/wiki/skills.rs::feinting`) gives the base, the curve, and the bonus from data |
| `skills.md`, `skill-benefits.md` | Sneak attack and Initiative go; Bluff: "feint as you attack" (no Feint ability link), the `talk_past` benefit its own line; who has Bluff (§4.2) |
| `abilities.md`, `controls-prompts.md` | the Feint ability and its target row go (`TERMS.md`'s Feinting row stays, on `skill-uses.md#feinting`) |
| `class-bard.md`, `class-thief.md` | Practised feint at 12; Bluff always for the thief |
| `combat.md` (Criticals: no vitals, stacking with sneak), `weapon-skills.md` (the `sneak` steps by rank), `fighting-styles.md`, `stances.md` (free blows: no Surprised), `status-effects.md`, `held.md`, `creature-numbers.md` (Surprise section), `creature-behaviour.md`, `creature-tricks.md`, `encounters.md` (ambushed: no check), `traps.md`, `terrain.md`, `teeming-dens.md`, `mimics.md`, `npcs.md`, `how-do-i.md`, `magic-items.md`, `affixes.md`, `abilities.md`, `classes.md`, `class-ascetic.md`, `class-bard.md` | links and sentences that name the retired rules |
| Generated (`xtask/src/wiki/`) | out: `surprise-ladders`, `surprise-check`, `exploit-ladder`; `creature-surprise` becomes the creatures' sneak steps and Spot; `surprise-rules` becomes the `[sneak]` numbers; new: **the multiplier's sources** (weapon skills by rank, talents) from data; class levels, skills, talents, statuses, resources, uniques, profane gifts follow from data |

### 9.3 Docs

`spec/10-combat.md` "Surprise and sneak attacks" (retitled "Sneak attacks": the rule, no
vitals, crit stacking, flat-footed, then aware), `spec/11-magic.md` (Openings out of the pools;
the uniques' lines), `spec/12-character.md` (skills); `docs/dev/surprise.md` (the multiplier,
`ambush.rs`), `docs/dev/openings.md` (deleted; `docs/dev/README.md`), `docs/dev/resources.md`,
`skills.md`, `weapon-skills.md`, `weapon-abilities.md`, `combat.md`, `creatures.md`,
`encounters.md`, `magic-items.md`, `status-effects.md`, `stats.md`, `progression.md`,
`companion.md`, `ranged-combat.md`, `screens.md`, `localization.md`, `cli.md` (the
`thrown_exploit` and `feint:DIR` action verbs and dump layers); the Bluff and feint lines in
`docs/dev/skills.md` (the rider, `talk_past` split) and wherever `docs/dev/` names the Feint
ability; `cargo xtask docs-check` after the moves.

## 10. Build slices

One PR each, each with core tests, a replay created and verified, and the wiki. Slices 1–3 need
not wait for the stealth design: until it lands, "unaware" is today's `World::unaware`.

1. **The multiplier.** ×2 for everyone; Protection once; crit stacking; no vitals −1; every
   blow of a multi-attack; attack spells as shots; no cap; the `[sneak]` table; `sneak` on weapon skills and creatures; Ambusher and Improved sneak attack as
   steps; the Sneak attack skill and the sneak dice retired (skill, drow option, Jack of all
   trades' except, creatures' skill); Knife in the dark and Hunter's shot on the new trigger.
   Wiki: the sneak attacks page, the sources table. Saves change.
2. **Initiative and Surprised retired.** The check, the status, the Initiative skill (five
   classes, the background), Wary, Cool head, Hair trigger, traps, the overworld ambush, Still
   mind, Fǣgerfōt, the profane gifts.
3. **Openings retired.** The resource, the mark, Exploit, Thrown exploit, Low blow, Patient
   blade, of Guile, the crystal family, the Fambles' and Stampers' openings, the client's rows
   and prompts, the action verb.
4. **The feint.** The Feint ability retired for everyone (ability, action, verb, lang en and fi,
   the wiki's Feinting); the rider for anyone trained in Bluff (§4.2: once per weapon attack
   action, the attacker's check, Staggered, mindless immune); Bluff's curves split
   (`feint`, `talk_past`) and its mark; Practised feint (thief and bard, 12); Bluff access
   (thief, merchant, half-elf, the two backgrounds). After 2 (Surprised gone). The mindless test
   reads the planned `mindless` flag if it has landed, else `has_vitals`.
5. **The thief.** Skulk (+2 Hide, +2 Quiet), Master thief (+1 step), the level table, the skills;
   the class page. After 1–4 (and after the stealth design's Lurk, Hide, Quiet, and Silent
   tread, which it lists).

## 11. Decided, and what is still open

**Decided by the owner** (#2562, 2026-12-03), and written in above: Ambusher needs Stealth 50; no
thief-only "counts as unaware" rules (Dirty fighting, Backstab, and Master thief's list are gone);
attack spells exactly as shots; every blow of a multi-attack takes the multiplier; no cap on the
sneak or the critical multiplier, and no capping code; Spot and Listen the thief's skills from the
start. Approved as recommended: dagger steps at ranks 3 and 8 and short blades at 6; Ambusher the
general-tree step; Improved sneak attack the thief's own +1 at 32; the creatures' steps (drow
stalker +1, sluagh +1, drow assassin +2); a hidden trap no longer surprises, and an overworld
ambush strikes at ×2 on a player who has not noticed it, with no check. Later the same day:

- **Feint, reworked** (supersedes the thief-only rider): a rider on weapon attacks for anyone
  trained in Bluff, once per attack action, 2d12 + Bluff's bonus against a high base + the
  target's Willpower, Staggered and nothing else, trained only, the mindless immune; the thief
  and the bard the same flat bonus by a class talent; **the active Feint retired for everyone**.
- **Bluff access**: always for bard, thief, aristocrat; optional at creation for merchant, witch,
  half-elf; out of the backgrounds.
- **Skulk** gives +2 Quiet as well as +2 Hide.
- **Lurk's free blow at most one a turn** ("can't murder multiple enemies"): the last draft's
  Master thief lifted it; that part is gone, replaced by a sneak step.

**Still open**: this design's readings where the owner's words leave a choice, each one line of
data or one sentence of rule to change.

1. **The feint's numbers** (§4.2): base **23**, Bluff's curve **+3 at 100, +5 at 200**, Practised
   feint **+4**. They give the owner's targets against a middling will (fresh 0.7–2.1 %, a
   high-Bluff thief 14.6 %); against the weak-willed (Willpower 10) a high-Bluff thief staggers
   38 % of its attacks. Base 24 takes every cell one row down.
2. **The feint's reach**: weapon blows at any reach, unarmed included; not shots, throws, or
   spells. Presence no longer counts. A failed feint says nothing.
3. **Practised feint's level**: **12** for both (the thief's Low blow slot; beside the bard's Fast
   healer). Until then a thief or bard feints at +0.
4. **Bluff training**: one feint roll in ten marks Bluff (`chance = 10`, from 50 on the action).
5. **Bluff access details**: the thief's Bluff 2d4+4, not known for; the merchant and the
   half-elf 40 % (the merchant loses it from known for); the two background lines give Spot 2d4
   (house games) and Appraise 1d4 (bad company) in its place.
6. **Mindless**: the planned separate `mindless` flag; until it lands, `has_vitals`, as today's
   feint.
7. **Master thief's capstone**: +1 to the sneak multiplier (×7 for a dagger thief at 60) with
   its −2 threat kept. Simple and data only; the alternative would be a stealth stat step
   (say +2 Hide and +2 Quiet), which Skulk and Silent tread already cover.
8. **Skulk** at level 1, +2 Hide and +2 Quiet; Silent tread at 50 as the stealth design has it.
