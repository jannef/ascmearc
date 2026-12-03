# Ascmearc — The thief and the sneak attack: a multiplier for everyone

Design document for the owner's review (#2562, 2026-12-03), written against `origin/main` at
52cf4909d. Nothing here is built; §10 cuts it into slices. It builds on the stealth design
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
4. The thief: wider access, the level table, the skills
5. What the numbers give
6. What replaces openings and Exploit in the thief's play
7. The talents and abilities the issue names
8. Everything that is retired, and where it was used
9. Data, wiki, docs
10. Build slices
11. For the owner to decide

## 1. Summary

**Sneak attack is everyone's.** Any actor, the player of any class and every creature, deals
×2 damage with any weapon on a target unaware of it. Everyone can grow that multiplier: dagger
and short-blade skill ranks, and one general talent anyone may pick. **The thief's edge is not
exclusivity.** It is **wider access** (more situations count as unaware for the thief) and
**a large skill set**, plus one step of multiplier of its own.

| Piece | Today | Proposed |
|---|---|---|
| What a sneak attack adds | Sneak dice (the Sneak attack skill's d6s, Ambusher, Improved sneak attack), after Protection, never doubled by a critical | **×2 damage**, any weapon, anyone; before Protection, which applies once; **criticals stack**: N × crit × sneak |
| Who has it | Whoever trains Sneak attack (thieves, some drow, eight creatures), plus two talents | **Everyone** |
| When | Target unaware, Surprised, or Stunned | Target **unaware** of the attacker, or **Stunned** (everyone); for the thief also more states (§4.1) |
| Defence | The surprising blow and Surprised are flat-footed | The sneak attack is **flat-footed** (no Dexterity, no Dodge) |
| No vitals | No critical confirmed, no sneak dice | **−1 to the sneak multiplier and to the critical multiplier**, never below ×1 |
| After the blow | Initiative check; failed, Surprised (flat-footed, slow next action) | The target is **aware**. No check, no Surprised |
| Growing it | More dice from the skill (5d6 at 100), Ambusher 1d6, Improved sneak attack 2d6 | **+1 steps**: daggers at ranks 3 and 8, short blades at rank 6, Ambusher (any class), Improved sneak attack (thief). Reachable: ×3 for anyone, ×4 short blades, ×5 daggers, ×6 the thief with daggers (§3) |
| The thief's repeated blows | Openings built by sneak attacks and feints, spent by Exploit and Thrown exploit; Low blow stuns | **Retired.** The thief makes more situations count: a foe that cannot step (level 1), a foe fighting someone else (level 12), a fleeing or slowed foe (level 60) (§4, §6) |
| Initiative | The Initiative skill; Wary, Cool head, Hair trigger | **Retired** (the owner's decision on #2562) |

## 2. The rule: ×2 against the unaware

The owner's decisions (#2562 "Decided"), made exact:

- **When.** An attack that rolls to hit (a blow at any reach, a shot, a throw, or an attack spell
  within `[sneak] missile_reach` cells, 6, Long reach's +3 kept) on a target that is **unaware**
  of the attacker, or **Stunned**, is a **sneak attack**. Unaware is the stealth design's "has not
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
  One attack: both hands of a two-weapon attack, and every blow of a single action that strikes
  several times (a flurry), are that attack (decided here; §11).
- **Stunned** counts as unaware for everyone: a flask of thunder, Thunderclap, Flare, Malison,
  the ascetic's Stunning strike all set up a ×2 blow for whoever strikes next.
- **The messages** stay as they are, vague: "You hit the sleeping kobold.", "You hit the
  unsuspecting kobold." (an unaware target), "You miss the stunned kobold."; a state the thief's
  talents count is named by its status's word ("You hit the webbed kobold."). "You keep your wits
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
| **Ambusher** (Shadow tree; needs Stealth 30, level 9, as now) | any class | `talents/ambusher.toml`: `{ kind = "sneak_step", value = 1 }` for 1d6 | +1 |
| **Improved sneak attack** (thief, level 32) | the thief | `talents/improved_sneak_attack.toml`: `sneak_step` 1 | +1 |
| A creature's own | a few creatures | `sneak = N` in its file (§8.4) | +N |

```toml
# weapon_skills.toml: added to the sneak multiplier of attacks with the skill, ranks 0 to 10
# daggers:      sneak = [0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2]
# short_blades: sneak = [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1]
```

The step comes from the **skill of the attack**: a dagger thrown uses the Thrown skill and gets
no dagger step; the stiletto is a dagger, the short sword a short blade. Rank 3 comes after a
few fights (190 marks); rank 6 about level 10 and rank 8 about level 25 for one who fights the
creatures of their level (the curve's own targets, `weapon_skills.toml` `[marks]`). A cap
`[sneak] most = 6` keeps a future source from running away (decided here; §11).

**What each can reach:**

| Who | Without Ambusher | With Ambusher |
|---|---|---|
| Anyone, any weapon | ×2 | ×3 |
| A short-blade user from rank 6 | ×3 | ×4 |
| A dagger user from rank 3 / from rank 8 | ×3 / ×4 | ×4 / ×5 |
| **The thief** with daggers, rank 8, from level 32 | ×5 | **×6** |
| The thief with any other weapon, from level 32 | ×3 | ×4 |

So a warrior who sneaks up with a great axe gets ×2 (×3 crit on top: ×6 on a sneak critical);
a ranger with Ambusher and daggers rank 8 reaches ×5; the thief has one more step and the
widest access (§4).

## 4. The thief: wider access, the level table, the skills

### 4.1 Wider access: what counts as unaware for the thief

Three thief talents, each a list of situations that **count as unaware for the thief only**: the
thief's blow then gets the full sneak attack (×M, flat-footed, Knife in the dark and Hunter's
shot fire), and the target becomes aware as after any sneak attack (already aware, it stays so).

| Level | Talent | Counts as unaware for the thief | Why |
|---|---|---|---|
| 1 | **Dirty fighting** (new) | a foe that **cannot step**: Held, Webbed, Pinned, Engulfed, Latched (the statuses with `blocks = ["step"]`) | a pinned foe cannot turn from the knife; webs, nets, a companion's grip, a Pinning shot, Trip, a Web spell, a hold set it up |
| 12 | **Backstab** (new) | a foe **fighting someone else**: its last attack, within `[thief] busy_turns` (3) turns, was at another, and it has not attacked the thief since | flanking without a flanking subsystem: an ally, a familiar, a companion, a charmed or summoned creature, or two monsters at each other's throats |
| 60 | **Master thief** (reworked) | a foe **fleeing or slowed**: Frightened, Staggered, Drowsy, Transfixed, Sluggish; and sneak attacks threaten a critical 2 lower (never below 3), as now | the capstone: almost any foe in trouble is open |

One effect kind for the lists, `{ kind = "counts_unaware", statuses = [...] }` (Dirty fighting
names the five; a status added later with `blocks = ["step"]` is added to the list by hand, so
the data says exactly what counts), and one for Backstab, `{ kind = "backstab", turns = 3 }`.
Stunned is everyone's (§2), so it is in no list.

Backstab and noticing: a foe busy with someone else that has **not noticed** the thief is
already unaware (and the stealth design's `busy` term makes it worse at noticing). Backstab is
for the foe that **has** noticed the thief but turns to fight another: the thief keeps
stabbing it with the multiplier while it does.

### 4.2 The level table (1–60)

| Level | Today | Proposed |
|---:|---|---|
| 1 | Sneak attack (openings; +2 initiative difficulty); Exploit | **Dirty fighting** (§4.1) |
| 6 | Lurk (an ability) | **Lurk** (passive: the stealth design §9.4) |
| 12 | Low blow | **Backstab** (§4.1) |
| 18 | Evasion; Thrown exploit | Evasion |
| 25 | Pack mule; Porter | Pack mule; Porter (unchanged) |
| 32 | Improved sneak attack (+2d6; exploit +1d6 an opening) | **Improved sneak attack**: +1 to the sneak multiplier |
| 40 | Vanishing act | Vanishing act (unchanged: a sneak attack that kills leaves you Light-footed) |
| 50 | Hide in plain sight | **Silent tread** (the stealth design's rename: +4 Quiet, silent unburdened) |
| 60 | Master thief (exploit threat and sure critical) | **Master thief** (§4.1; keeps −2 threat on sneak attacks) |

Bonus talents unchanged (levels 4, 10, 16, 22, 28, 34, 46, 58; Shadow, Finesse, Delver): the
level-10 pick can be Ambusher. So a thief with daggers has ×3 from rank 3 (a few fights in),
×4 with Ambusher from level 10, ×5 at rank 8 (about 25), and ×6 from 32.

### 4.3 The skills

The thief loses Sneak attack (2d6+10, known for) and Initiative (2d4+4). The owner: only the
thief's gap is filled. Two senses fill it, the stealth design's Notice and Listen, so the thief
is the class that sees and hears the hidden:

| Skill | Today | Proposed |
|---|---|---|
| Sneak attack | 2d6+10, known for | **gone** |
| Initiative | 2d4+4 | **gone** |
| Spot (Notice) | 2d4+4 | **2d6+10, known for** |
| Listen | optional, 30 % 2d4 | **2d4+4, trained** |
| Open lock, Steal, Stealth, Tumble, Detect traps, Disable device | 2d6+10, known for | unchanged |
| Appraise, Negotiation, Escape artist | 2d4+4 | unchanged |
| Search | 2d6+4 | unchanged |
| Optional: Balance 20 %, Bluff 30 % | | unchanged (Listen leaves the list) |

Thirteen trained skills, seven known for, as now: still the widest set of any class. Weapon
skills unchanged (daggers 2, thrown 1; Twin Blades or Duelist).

## 5. What the numbers give

**How these were computed.** Average damage of one hit, from the dice exactly; Protection's
average soak (`protection.md`: between half, rounded up, and all) taken once after the
multiplier; foes from the generated creature tables (hit points, Protection). The blow N is a
thief's dagger: level 1, 1d4 (2.5); level 20, 1d4 + Strength 1 + daggers rank 6's 2 + Sharp 2
(7.5); level 40, 1d4 + 2 + rank 8's 3 + Sharp 5 (12.5); level 60, 1d4 + 3 + rank 10's 5 + Sharp 7
(17.5). Today's sneak dice are an estimate of a thief's Sneak attack skill (17 at level 1, about
60 at 20, 110 at 40, 160 at 60: 1d6, 3d6, 5d6, 6d6) plus Improved sneak attack's 2d6 from 32 and
Ambusher's 1d6 from 10. The proposed thief has Ambusher too, and the dagger ranks above (×4 at
20, ×6 from 32).

Each cell is **a hit / a confirmed critical** (dagger crit ×2).

| Level, foe (hit points, Protection) | No sneak | Today's thief | ×2 (anyone) | ×3 (Ambusher, any weapon) | ×5 (dagger user, Ambusher) | **Thief** |
|---|---|---|---|---|---|---|
| 1, goblin (6, 0) | 2.5 / 5 | 6 / 8.5 | 5 / 10 | — | — | ×2: **5 / 10** (×3 from dagger rank 3: 7.5 / 15) |
| 1, skeleton (11, 0; no vitals) | 2.5 / 2.5 | 2.5 / 2.5 | 2.5 / 2.5 | — | — | ×2 → ×1: **2.5 / 2.5** |
| 20, orc war chief (70, 0) | 7.5 / 15 | 21.5 / 29 | 15 / 30 | 22.5 / 45 | — | ×4: **30 / 60** |
| 20, revenant (73, 1) | 6.5 / 14 | 20.5 / 28 | 14 / 29 | 21.5 / 44 | — | ×4: **29 / 59** |
| 40, marilith (128, 6) | 8 / 20.5 | 36 / 48.5 | 20.5 / 45.5 | 33 / 70.5 | 58 / 120.5 | ×6: **70.5 / 145.5** |
| 40, bone colossus (291, 6; no vitals) | 8 / 8 | 8 / 8 | 8 / 8 | 20.5 / 20.5 | 45.5 / 45.5 | ×6 → ×5: **58 / 58** |
| 60, dread lord (184, 0) | 17.5 / 35 | 49 / 66.5 | 35 / 70 | 52.5 / 105 | 87.5 / 175 | ×6: **105 / 210** |
| 60, elder vampire (106, 6) | 13 / 30.5 | 44.5 / 62 | 30.5 / 65.5 | 48 / 100.5 | 83 / 170.5 | ×6: **100.5 / 205.5** |
| 60, balor (457, 10) | 10 / 27.5 | 41.5 / 59 | 27.5 / 62.5 | 45 / 97.5 | 80 / 167.5 | ×6: **97.5 / 202.5** |

What it says:

- **Level 1**: ×2 is a little below today's 1d6 on a 1d4 dagger (5 against 6); the dagger's first
  step at rank 3, a few fights in, makes it 7.5. What changes most at level 1 is that the opener
  happens at all (the stealth design §8) and that a webbed or held foe counts (§4.1).
- **Level 20**: the thief's sneak hit is about 1.4 times today's, its sneak critical twice
  today's. A plain fighter's ×2 opener is about today's thief without a critical.
- **Level 40 to 60**: the thief's sneak hit is about twice today's, a sneak critical three times:
  a sneak critical kills a marilith or an elder vampire, takes most of a dread lord, and Protection
  stops mattering much (it comes off once). The multiplier scales with the weapon's magic and rank,
  where dice fell behind.
- **No vitals**: today nothing; now a ×3 or better attacker still gets a real blow (the owner's
  −1), so the thief is not helpless in a crypt.
- A sneak critical is common for the thief: a dagger at rank 8 threatens on 18–24 (19.4 % of
  rolls), Master thief's −2 on 16–24 (31 %), before confirmation.

## 6. What replaces openings and Exploit in the thief's play

Today the thief's fight was: one sneak attack (if any), then openings built and spent on one big
Exploit, a combo-point loop the owner calls "too much like a WoW rogue". Under this design the
thief's loop is **to make the foe count as unaware again**, by situations, not a meter:

1. **The opener**, from hiding (the stealth design: dark, still, Lurk's free blow): ×M, flat-footed.
2. **Pin it**: a web (Web spell, a web on the floor), a hold, a Pinning shot or Trip, a net or a
   companion's grip: Dirty fighting keeps every blow at ×M while it cannot step.
3. **Let someone else hold its attention**: an ally, a familiar, a summoned or charmed creature,
   or two monsters fighting each other: Backstab, from 12.
4. **Stun it**: a flask of thunder, Thunderclap, Flare (everyone's ×2; the thief's ×M).
5. **Vanish and come back**: break sight, drink invisibility, or step into the dark; once the
   foe has lost the thief (the stealth design's forgetting) the next blow is an opener again.
   Vanishing act's Light-footed after a sneak kill makes the step away free.
6. From 60, **anything in trouble**: a fleeing, staggered, drowsy, transfixed or sluggish foe.

No pool, no mark, no ability to press: the abilities menu (`a`) loses Exploit and Thrown
exploit, and the thief's tools are throwables, statuses, allies, and the dark.

## 7. The talents and abilities the issue names

| Name | Who | Today | Becomes |
|---|---|---|---|
| **Ambusher** | Shadow pick (Stealth 30, level 9) | +1d6 sneak dice | **+1 to the sneak multiplier**, any class: the general-tree source |
| **Vanishing act** | thief 40 | a sneak attack that kills: Light-footed | unchanged |
| **Master thief** | thief 60 | sneak threat −2; exploit threat −4 an opening, sure critical at 5 | §4.1: fleeing or slowed foes count as unaware; sneak threat −2 kept; the exploit parts go |
| **Improved sneak attack** | thief 32 | +2d6; exploit +1d6 an opening | **+1 to the sneak multiplier**; the exploit part goes |
| **Knife in the dark** | daggers rank 5 | a dagger sneak attack that hits: Bleeding 1 | unchanged (it now fires for anyone's dagger sneak attack) |
| **Hunter's shot** | Marksman style rank 6 | a shot sneak attack that hits: Pinned 1d2 | unchanged; note it pins, so the thief's Dirty fighting then counts the target |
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
| `talents/dirty_fighting.toml`, `talents/backstab.toml` | new (§4.1) |
| `talents/improved_sneak_attack.toml`, `master_thief.toml`, `ambusher.toml` | new effects and descriptions (§7) |
| `talents/README.toml` | effect kinds out: `grants_resource` for openings only by use, `surprise_difficulty`, `initiative_bonus`, `surprise_ease`, `startled_blow`, `exploit`, `exploit_dice`, `exploit_status`, `exploit_to_hit`, `exploit_threat`, `thrown_exploit`, `ambush` (dice); in: `sneak_step`, `counts_unaware`, `backstab`; `ambush_threat` stays |
| `talents/jack_of_all_trades.toml` | `except = ["sneak_attack"]` goes (nothing to except) |
| `resources.toml` | the `openings` resource goes; the `marked` field and the `sneak_attack`, `feint`, `mark_kill` build events go (no other holder) |
| `affixes/of_guile.toml` | deleted (openings' maximum) |
| `crystals.toml` | the `openings` family and its place in the two category lists go |
| `uniques/fambles.toml` | `opening = true` goes from its power (pilfering stays) |
| `uniques/stampers.toml` | its Approach power: the first blow "counts as unaware" (×M); the "two openings" go |
| `uniques/faegerfot.toml` | "lost to being Surprised" becomes lost to a sneak attack landing on the wearer |
| `uniques/sonneles.toml`, `dierne.toml`, `eorthfaest.toml` | comments only (sneak dice → multiplier) |
| `surprise.toml` | `[surprise]` loses `status`, `difficulty`, `memory_turns` (moved by the stealth design); becomes `[sneak]`: `multiplier = 2`, `no_vitals_less = 1`, `missile_reach = 6`, `most = 6`; `no_vitals` stays; `[thief] busy_turns = 3` (Backstab) |
| `weapon_skills.toml` | `sneak` lists on daggers and short blades (§3); the header documents the field |
| `rules/feint.toml` | `status = "staggered"` for `surprised` (§11: the feint slows the foe; no flat-footed) |
| `talents/still_mind.toml` | `"surprised"` leaves Stillness's list |
| `classes/08-thief.toml` | skills, known for, optional skills (§4.3); the level table (§4.2); its comments |
| `classes/01-berserker.toml`, `02-bard.toml`, `05-ascetic.toml`, `07-ranger.toml`, `11-warrior.toml` | `initiative` leaves their skills ("others can suck it") |
| `background/04-youth.toml` | the fateful fighter's `skill = { initiative = "2d4" }` goes (marks and stats stay) |
| `races.toml` | the drow's `optional_skills = { sneak_attack = ... }` goes (everyone sneaks now) |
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
| Talents new: `dirty_fighting`, `backstab` | in their files (§9.1) | lexicon and data entries added |
| Talents changed: `ambusher`, `improved_sneak_attack`, `master_thief` | descriptions (§9.1) | `fi/data/talent.toml` rewritten and restamped |
| Skills `sneak_attack`, `initiative` | their files | `fi/lexicon/skill.toml`, `fi/data/skill.toml` deleted |
| Status `surprised` | its file (`name`, `start` "You are taken by surprise!", `end` "You recover your wits.") | `fi/lexicon/status.toml`, `status_seen.toml`, `fi/data/status.toml` deleted |
| Resource `openings` | `resources.toml` (`lacking` "you have no opening") | `fi/lexicon/resource.toml`, `fi/data/resources.toml` deleted |
| Abilities `exploit`, `thrown_exploit` | — | `fi/lexicon/ability.toml` deleted |
| Affix `of_guile`, crystal family `openings` | their data | `fi/lexicon/affix.toml`, `fi/lexicon/seal_family.toml` deleted |
| `en/messages/combat.toml` | `keep_wits`, `whirls` deleted | same in `fi/messages/combat.toml` |
| `en/messages/classes.toml` | `cannot_exploit_with`, `openings_in_guard`, `openings_in_guard_unseen`, `openings_lost`, `openings_lost_unseen`, `press_your_openings`, `strike_at_opening`, `tear_into_every_opening`, its `no_vital_spot` (the exploit's; combat's stays for Vital strike), and the header comment | same in `fi/messages/classes.toml` |
| `en/ui/target.toml` `prompt_exploit`; `en/ui/object_screen.toml` `empty_thrown_exploit`, `title_thrown_exploit`; `en/ui/look.toml` `your_mark` | deleted | same in `fi/ui/` |
| Uniques `fambles`, `stampers`, `faegerfot` | power phrases where they name openings or surprise | `fi/data/unique.toml` restamped |
| Profane gifts (five), the thief's class description if touched | descriptions | `fi/data/` restamped |

### 8.3 Code (for the build, not this PR)

| Goes | Where |
|---|---|
| Openings, the mark, Exploit, Thrown exploit | `world/classes/openings.rs`, `mark.rs` (and `openings_tests.rs`, `mark_tests.rs`, `world/combat/thrown_exploit_tests.rs`); `ability.rs`, `content/class.rs`, `world/classes/class_ability.rs`, `world/classes/thief.rs`, `world/combat/weapon_active.rs`, `item_list.rs`, `action/mod.rs` and `action/text.rs` (the `thrown_exploit` verb; `docs/dev/cli.md`), `world/turn/actor.rs`, `world/levels/travel.rs`, `world/allies/sic.rs`, `world/skills/gather.rs`, `world/combat/pilfer.rs`, `world/combat/approach.rs`, `world/character/resource.rs`, `content/resource.rs` (`marked`, three build events), `content/unique.rs`, `talent/resource.rs`; perception and dumps (`perception/own.rs`, `seen.rs`, `truth.rs`; `dump/actors.rs`, `character.rs`, `layer.rs`, `mod.rs`, `progress.rs`) |
| The initiative check, Surprised, Hair trigger's startled blow, Cool head | `world/combat/surprise.rs` (keeps `unaware`, the caught words, `FLAT_FOOTED`), `world/combat/free_blow.rs` (startled), `talent/offence.rs` (`startled_blow`), `talent/stealth.rs` (initiative, surprise ease, exploit), `content/surprise.rs`, `content/status.rs`, `content/feint.rs`, `content/access_rules.rs`, `content/stat_training.rs`, `world/skills/feint.rs`, `world/combat/gather.rs` (Fǣgerfōt), `world/magic/cast.rs` (the spell's check), `world/fixtures/trap.rs` (a hidden trap no longer surprises), `world/levels/encounter_area.rs` (an ambushed player: no check), `status.rs` |
| Sneak dice | `world/combat/ambush.rs` (`sneak_dice`, `ambushed` → the multiplier, applied as `crit` is in `combat.rs::resolve`: times = crit × sneak, each less one without vitals), `combat.rs` (`Target::no_criticals` → a multiplier reduction), `skills.rs` (`SneakDice`, `Surprise`, `Initiative`, `SurpriseEase`), `content/weapon_skill.rs` (the `sneak` list), `content/creature.rs` (`sneak`), `world/combat/nightside.rs` (reads "counts as unaware") |
| The client | `crates/ascmearc/src/ui/target.rs`, `object_screen.rs`, `screens.rs`, `mod.rs`, `input.rs`, `abilities_screen.rs`, `character_screen.rs` (the openings row, Surprised), `level_up_screen.rs`, `look.rs` ("your mark"), `skills_screen.rs`, `chargen_screen.rs`; snapshot cases `screen_snapshots/abilities.rs`, `pages.rs`, `shops.rs` |
| The wiki's generators | `xtask/src/wiki/surprise.rs` (the ladders and the initiative odds go; a multiplier table comes), `resources.rs` (the exploit ladder), `creatures.rs` (the creature surprise table), `skills.rs`, `talents/stealth.rs`, `talents/offence.rs`, `abilities.rs`, `class_guide.rs`, `encounters.rs`, `healing.rs`, `uniques.rs`, `talents.rs`, `mod.rs` |
| Tests that follow | `ambush_tests.rs`, `surprise_tests.rs`, `surprise_words_tests.rs`, `vitals_tests.rs`, `weapon_ability_tests.rs`, `stunning_strike_tests.rs`, `approach_tests.rs`, `pilfer_tests.rs`, `gather_tests.rs`, `feint_tests.rs`, `class_rogue_tests.rs`, `class_active_tests.rs`, `resource_talent_tests.rs`, `resource_tests.rs`, `talent_tests.rs`, `talent_wits_tests.rs`, `body_talent_tests.rs`, `stat_paths_tests.rs`, `ascetic_tests.rs`, `encounter_tests.rs`, `escape_tests.rs`, `retribution_tests.rs`, `organist_tests.rs`, `stair_followers_tests.rs`, `bestiary_tests.rs`, `den_tests.rs`, `mimic_tests.rs`, `content/tests.rs`, `magic/tests.rs`, `tests/action_fuzz.rs`; the dump snapshots (`showcase_*`) if they print openings |

### 8.4 Who used them, and what they get

| Who | Used | Gets |
|---|---|---|
| Thief | Sneak attack skill and talent, Exploit, Thrown exploit, Low blow, openings, Initiative | §4 |
| Berserker, bard, ascetic, ranger, warrior | the Initiative skill | nothing (the owner) |
| Bard | the feint (Bluff): Surprised, so flat-footed and sneak dice for the next blow | the feint staggers (§11) |
| Drow (race) | an optional Sneak attack skill, 40 % | nothing: everyone sneaks |
| Any class | Ambusher; Wary, Cool head, Hair trigger | Ambusher's step; the three are cut |
| Creatures with sneak dice | barrow spider 1d6, darkling 2d6, meenlock 2d6, quickling 2d6, redcap 2d6, Āttorcoppe 2d6, drow stalker 4d6, sluagh 5d6, drow assassin 6d6 | everyone's ×2; **steps for the three that were the deadliest**: drow stalker `sneak = 1` (×3), sluagh `sneak = 1` (×3), drow assassin `sneak = 2` (×4) |
| Creatures with Initiative | the nine above and the gatewarden, Gnægan, Nihtscinna, Nīðdraca, Wælcyrge | nothing |
| Profane gifts | Many-eyed +2, Lead-footed −2, Palsied −4, the Chooser's quickness +6, Hollow of the night +4 initiative | Many-eyed +2 Notice; the rest lose that part |

A creature's multiplier is the same rule: `[sneak] multiplier` + its `sneak` + its weapon
skill's `sneak` at its rank. A barrow spider biting a player who has not noticed it does ×2.

## 9. Data, wiki, docs

### 9.1 The new and changed talents (English; Finnish to be written with them)

| Id | Name | Effects | Description |
|---|---|---|---|
| `dirty_fighting` | Dirty fighting | `counts_unaware`, statuses Held, Webbed, Pinned, Engulfed, Latched | "A foe that cannot step away cannot turn from your knife: you strike it as if it never saw you coming." |
| `backstab` | Backstab | `backstab`, turns 3 | "A foe that turns to fight someone else shows you its back: you strike it as if it never saw you." |
| `improved_sneak_attack` | Improved sneak attack | `sneak_step` 1 | "Your blows on a foe caught unawares cut deeper still." |
| `master_thief` | Master thief | `counts_unaware` Frightened, Staggered, Drowsy, Transfixed, Sluggish; `ambush_threat` 2 | "A foe in trouble is a foe caught unawares: one that flees, reels, or is slowed is open to you, and your blows on the unwary find the telling spot more often." |
| `ambusher` | Ambusher | `sneak_step` 1 | "Your blows and shots on a creature that has not seen you cut deeper." |

### 9.2 Wiki pages and tables

The wiki says plainly: **anyone can sneak attack**, and the thief is the one who finds the most
chances to.

| Page | Change |
|---|---|
| `surprise.md` → retitled **Sneak attacks** (`sneak-attacks.md`) | rewritten: the rule (§2) first, then the multiplier's sources (§3), no vitals, creatures; the initiative check, Surprised, "What the attack says" for the check go; worked example: a dagger sneak critical, rolls and Protection |
| `openings.md` | deleted; `SUMMARY.md` and `TERMS.md` rows go |
| `class-thief.md` | "How to play" rewritten (§6); the abilities section (§4.1) |
| `resources.md` | Openings leaves the lists; "sneak attack" builds nothing |
| `skills.md`, `skill-benefits.md`, `skill-uses.md` (Feinting) | Sneak attack and Initiative go; the feint staggers |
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
`thrown_exploit` action verb and dump layers); `cargo xtask docs-check` after the moves.

## 10. Build slices

One PR each, each with core tests, a replay created and verified, and the wiki. Slices 1–3 need
not wait for the stealth design: until it lands, "unaware" is today's `World::unaware`.

1. **The multiplier.** ×2 for everyone; Protection once; crit stacking; no vitals −1; the
   `[sneak]` table; `sneak` on weapon skills and creatures; Ambusher and Improved sneak attack as
   steps; the Sneak attack skill and the sneak dice retired (skill, drow option, Jack of all
   trades' except, creatures' skill); Knife in the dark and Hunter's shot on the new trigger.
   Wiki: the sneak attacks page, the sources table. Saves change.
2. **Initiative and Surprised retired.** The check, the status, the Initiative skill (five
   classes, the background), Wary, Cool head, Hair trigger, the feint's status, traps, the
   overworld ambush, Still mind, Fǣgerfōt, the profane gifts.
3. **Openings retired.** The resource, the mark, Exploit, Thrown exploit, Low blow, Patient
   blade, of Guile, the crystal family, the Fambles' and Stampers' openings, the client's rows
   and prompts, the action verb.
4. **The thief.** Dirty fighting, Backstab, Master thief, the level table, the skills; the class
   page. After 1–3 (and after the stealth design's Lurk and Silent tread, which it lists).

## 11. For the owner to decide

Each with the recommendation this design is written to; one line of data to change.

1. **Where the weapon steps sit**: daggers at ranks **3 and 8**, short blades at rank **6**, each
   +1. (Owner's idea: two dagger steps, one short-blade step.)
2. **The general-tree step is Ambusher** (Shadow, Stealth 30, level 9), +1 for any class; no
   other general talent.
3. **The thief's own multiplier step**: Improved sneak attack +1 at 32 (thief top ×6), or none
   (top ×5: the thief's edge then wholly access).
4. **The thief's access lists**: cannot step (1), fighting someone else (12), fleeing or slowed
   (60).
5. **The feint**: it leaves the foe Staggered (its next action slower) instead of Surprised: no
   new status, and no longer flat-footed. Staggered counts for the thief only from Master thief,
   so feint-and-stab is not a level-1 loop.
6. **Attack spells** within 6 cells get the multiplier, as they got the dice.
7. **One attack, one multiplier**: both hands of a two-weapon attack and every blow of a flurry
   get it; the target is aware after the whole attack.
8. **The cap**: the sneak multiplier at most ×6 (`most`), the critical on top.
9. **Creatures' steps**: drow stalker +1, sluagh +1, drow assassin +2; the rest ×2.
10. **A hidden trap no longer surprises**; an ambushed party on the overworld gets its first
    blows at ×2 on a player who has not noticed it, with no check.
11. **The thief's skills**: Spot 2d6+10 (known for) and Listen 2d4+4 in place of Sneak attack and
    Initiative.
