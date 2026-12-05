# The Ranger: a thinner class, Focus into stamina, and Quarry (#2800)

Part of #2791. The final design, merged from round 1 (this file's earlier version) and round 2
(the PR comment "Round 2 design (fresh context)"). Against `origin/main` 3ce4b3787. Nothing here
is built.

## Summary

- **Common system: Quarry**, a hunter's mark (D&D 2024's Favored Enemy became Hunter's Mark).
  Anyone trained in Survival marks one creature they see; blows at it are surer and deadlier, and
  they sense it nearby through stone. It replaces the kill-count Favoured prey, a passive the player
  never chooses. **It gets its own clean-slate design issue**, as rage, martial arts and polymorph
  did: it adds run state, an ability, a perception sense and a skill benefit, and collides with
  Fēolaga's existing Quarry power. Only its sketch is here (§2).
- **Focus is deleted, into stamina**, following martial arts ("Ki is removed, and stamina is a
  pool every character holds"). Rapid shot, Steady hand, the of Steadiness suffix and the crystals'
  focus family go. **Volley becomes a Marksman weapon ability** (value 80, 6 stamina) for anyone.
- **Archery stances: no.** Marksman is already the archery style with its own ladder.
- **What is left of the ranger**: its skills and kit, Fletcher, Animal companion, Stalker's eye,
  and Favoured prey and Master hunter as the Quarry enhancers (once Quarry lands).
- **Machinery**: here, 1 weapon-ability effect arm (`volley`). **Removed**: the Focus pool,
  Rapid shot, Steady hand, `ClassActive::Volley`, `of_steadiness`, the crystals' focus entries.
  Quarry's 4 pieces are counted in its own issue.

## 1. Round 1 vs round 2

| Question | Round 1 | Round 2 | Kept |
|---|---|---|---|
| A common system? | none: "a pickable talent in data" | Quarry, a hunter's mark | round 2 |
| Thinner? | no: "The ranger's table keeps every row" | 3 rows go, 2 become enhancers | round 2 |
| Class-only machinery removed | none ("Removed: nothing") | Focus, Rapid shot, Steady hand, `ClassActive::Volley` | round 2 |
| Owner rulings | uses the method rejected on #2973 ("almost worthless"); keeps Focus "as Ki", but Ki is removed (`martial-arts.md:8`) | follows the Ki ruling; keeps Stalker's eye as ruled | round 2 |
| Size | smallest (data + 1 arm) | 4 new pieces for Quarry, 1 effect arm | round 2, Quarry split out |
| Got right | Witch familiar overlap; Stalker's eye quote; slice and test detail | the system; Marksman already speeds shots | both |
| Got wrong | Volley "new weapon-active machinery": payment and `aim = "cell"` exist (`weapon_abilities/gap_shot.toml:8-9`) | the name `quarry` is taken (§2); Focus→stamina needs #3017 first; Quarry sized as a slice, not a design | fixed here |

## 2. Quarry: a sketch for its own design issue

| Part | Sketch (round 2's, to be redesigned from a clean slate) |
|---|---|
| Who | anyone trained in Survival, given the Mark quarry ability as Forage is given (`ability.rs:111-115`) |
| Use | aimed at a seen hostile; a little stamina and a wait's time; earns a Survival mark |
| One at a time | one quarry; marking another, its death, or leaving the level ends it |
| Bonus | to-hit and damage at the quarry, read where Favoured prey is read now (`world/combat/ambush.rs:265-272`) |
| Tracking | the quarry is sensed within a Survival-grown radius, as Hunter's bond's nose senses (`perception/seeing.rs:336-340`) |
| Allies | Pack tactics' `shares_favoured_prey` (`talents/pack_tactics.toml:11`) becomes `shares_quarry` |

**Open for that design, not here:**
- **The name is taken.** Fēolaga's power is already `Power::Quarry`: what its arrows hit becomes
  the companion's quarry (`world/allies/quarry.rs:1-15`, `CompanionData::quarry`). The design either
  folds it in (your shot marks your quarry) or picks another word.
- Whether Sworn foe (`talents/sworn_foe.toml`, any chosen tag) stays beside Quarry.
- Removing `quests.prey()` (`world/people/quest.rs:175`; read at `ambush.rs:269`, `pack.rs:79`).

Until Quarry lands, Favoured prey, Master hunter and Pack tactics stay as they are.

## 3. Focus into stamina (this design's slice)

Needs universal stamina first (#3017, Martial arts 1/8; today stamina is a pool some hold,
`resources.toml:101-108`).

| Site | After |
|---|---|
| Focus (`resources.toml:62-69`) | deleted |
| Rapid shot (`talents/rapid_shot.toml`, 2 Focus for 10 % off a shot) | deleted: Marksman already speeds shots for anyone, `speed = [[0, 0], [100, 15]]` (`weapon_skills.toml:456-466`) |
| Volley (`talents/volley.toml`, 6 Focus) | `weapon_abilities/volley.toml`: Marksman 80, active, `aim = "cell"`, `stamina = 6`, effect `volley { shots = 3 }`. One `WeaponDoes` arm (`content/weapon_ability.rs:293`) calls the loop that stays in `volley.rs`. `ClassActive::Volley` and its arms go (`content/class.rs:522,577,608,664,712`) |
| Steady hand (`needs = { class = "ranger" }`) | deleted |
| of Steadiness (`affixes/of_steadiness.toml:5`) | deleted |
| crystals' focus family (`crystals.toml:65,77,210`) | deleted |
| Fēolaga `per_bite` (`uniques/feolaga.toml:19`) | `resource = "stamina"` |
| `focus.rs`, `focus_tests.rs` | gone; `focus::hold` moves to its caller `classes/class.rs` |

Volley no longer needs round 1's menu arm or `class_holders` line: a weapon ability is listed by
its skill, like Gap shot.

## 4. What is left of the Ranger

| Level | Talent | After |
|---|---|---|
| 1 | Fletcher, Animal companion, Wild kinship | unchanged |
| 1 | Favoured prey | unchanged now; becomes the Quarry enhancer (marking free, larger bonus) in Quarry's design |
| 2 | Stalker's eye | unchanged (ruling below) |
| 6-40 | Tracker, Barkskin, Nightsight, Water walking, Pack tactics, Hunter's bond, Sic 'em, Evasion | unchanged (shared kinds, spells, Wayfarer picks: #2793) |
| 12 | Rapid shot | **removed** |
| 50 | Volley | **removed**: Marksman 80 for anyone |
| 60 | Master hunter | unchanged now; its `favoured_prey` line moves onto Quarry later |

Skills and kit unchanged (`classes/07-ranger.toml:6`).

**Stalker's eye stays the ranger's.** The owner on #776 (2026-11-01): *"Stalker's eye goes to
rangers free at a low empty level (not pickable)"*. `sees_unaware` is not ranger-only
(`profane/many_eyed.toml:10`, `deep_eyed.toml:12`).

**The Witch's familiar (#2979)** needs no change: Pack tactics and Sic read only the companion
(`world/allies/pack.rs:36`), and a familiar is not one (`world/allies/companion.rs:56-62`).

## 5. Slice (test-first), after #3017

**Focus out, Volley a weapon ability.** Red: `use:volley:X,Y` by a commoner with Marksman 80 and
6 stamina looses 3 shots (today refused: no Volley). Then delete Rapid shot, Steady hand, the
suffix, the crystals' entries and Focus; `focus_tests.rs` goes with its code.

May move: `abilities-menu-sic` (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs`), runs
with `levelup:auto`, `crates/ascmearc-core/tests/action_fuzz.rs` (`"volley"`). No golden.

Docs: `docs/dev/resources.md`, `progression.md`; wiki `focus.md` (deleted), `class-ranger.md`,
`resources.md`, `affixes.md`, `TERMS.md`, the weapon-abilities table (generated); en and fi lang
(`data/talent`, `lexicon`). Saves are pinned per version: no shim.

## 6. Owner questions

1. **Quarry as its own clean-slate design issue?** *Recommend yes*: a common system with 4 new
   pieces and a name clash with Fēolaga's power; Favoured prey and Master hunter move onto it there.
2. **Volley at Marksman 80 or 100?** *Recommend 80*: 100 is the ladder's top, kept free.
3. **Rapid shot deleted, not moved?** A ranger loses 10 % off shots at level 12. *Recommend
   delete*: Marksman's speed curve already does it for anyone.
