# The Ranger: a thinner class, Focus into stamina, and Quarry (#2800)

**Built; this file is history** (#3130, #3131). Current behaviour is in `docs/dev/resources.md`,
`docs/dev/weapon-abilities.md`, and the wiki's ranger page.

Part of #2791. The final design, merged from round 1 (this file's earlier version) and round 2
(the PR comment "Round 2 design (fresh context)"). Against `origin/main` 3ce4b3787. Nothing here
is built.

**Approved by the owner, 2026-12-06** (#2983): *"do as recommended with ranger"*. Approved as it
stands, except Quarry, which was **cut, #3145** (the owner, on #3136: "just cut it from the
game"). The answers
are in §6.

## Summary

- **Common system: Quarry**, a hunter's mark (D&D 2024's Favored Enemy became Hunter's Mark).
  Anyone trained in Survival marks one creature they see; blows at it are surer and deadlier, and
  they sense it nearby through stone. **Cut, #3145**: with it went the kill-count Favoured prey,
  Master hunter's prey bonus, Pack tactics' share of it, and Fēolaga's Quarry power. Only round
  2's sketch is here (§2), and it binds nothing.
- **Focus is deleted, into stamina**, following martial arts ("Ki is removed, and stamina is a
  pool every character holds"). Rapid shot, Steady hand, the of Steadiness suffix and the crystals'
  focus family go. **Volley becomes a Marksman weapon ability** (value 80, 6 stamina) for anyone.
- **Archery stances: no.** Marksman is already the archery style with its own ladder.
- **What is left of the ranger**: its skills and kit, Fletcher, Animal companion, Stalker's eye,
  and Master hunter (its bow and crossbow threat; its prey half cut, #3145).
- **Machinery**: here, 1 weapon-ability effect arm (`volley`). **Removed**: the Focus pool,
  Rapid shot, Steady hand, `ClassActive::Volley`, `of_steadiness`, the crystals' focus entries.
  Quarry: cut, #3145.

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

## 2. Quarry: cut, #3145

Not part of this design and in none of its slices: the owner cut it (#3145). Round 2's sketch is
kept below only as a record of what was proposed.

| Part | Sketch (round 2's, to be redesigned from a clean slate) |
|---|---|
| Who | anyone trained in Survival, given the Mark quarry ability as Forage is given (`ability.rs:111-115`) |
| Use | aimed at a seen hostile; a little stamina and a wait's time; earns a Survival mark |
| One at a time | one quarry; marking another, its death, or leaving the level ends it |
| Bonus | to-hit and damage at the quarry, read where Favoured prey is read now (`world/combat/ambush.rs:265-272`) |
| Tracking | the quarry is sensed within a Survival-grown radius, as Hunter's bond's nose senses (`perception/seeing.rs:336-340`) |
| Allies | Pack tactics' `shares_favoured_prey` (`talents/pack_tactics.toml:11`) becomes `shares_quarry` |

## 3. Focus into stamina (this design's slices)

Needs universal stamina first (#3017, Martial arts 1/8: merged).

| Site | After |
|---|---|
| Focus (`resources.toml:62-69`) | deleted |
| Rapid shot (`talents/rapid_shot.toml`, 2 Focus for 10 % off a shot) | deleted: Marksman already speeds shots for anyone, `speed = [[0, 0], [100, 15]]` (`weapon_skills.toml:456-466`) |
| Volley (`talents/volley.toml`, 6 Focus) | `weapon_abilities/volley.toml`: Marksman 80, active, `aim = "cell"`, `stamina = 6`, effect `volley { shots = 3 }`. One `WeaponDoes` arm (`content/weapon_ability.rs:293`) calls the loop that stays in `volley.rs`. `ClassActive::Volley` and its arms go (`content/class.rs:522,577,608,664,712`) |
| Steady hand (`needs = { class = "ranger" }`) | deleted |
| of Steadiness (`affixes/of_steadiness.toml:5`) | deleted |
| Onrǣs (`uniques/onraes.toml:16`, `of_steadiness=4`) | `tireless=4`: the same +4, to stamina (boots take Tireless) |
| crystals' focus family (`crystals.toml:65,77,210`) | deleted |
| Fēolaga `per_bite` (`uniques/feolaga.toml:19`) | `resource = "stamina"` |
| `focus.rs`, `focus_tests.rs` | gone; `focus::hold` moves to its caller `classes/class.rs` |
| Sic's doc comment, "for focus" (`content/class.rs:525`) | "for stamina" (Sic is paid in stamina already, `talents/sic.toml:11`) |

Volley no longer needs round 1's menu arm or `class_holders` line: a weapon ability is listed by
its skill, like Gap shot.

## 4. What is left of the Ranger

| Level | Talent | After |
|---|---|---|
| 1 | Fletcher, Animal companion, Wild kinship | unchanged |
| 1 | Favoured prey | **cut**, #3145 |
| 2 | Stalker's eye | unchanged (ruling below) |
| 6-40 | Tracker, Barkskin, Nightsight, Water walking, Pack tactics, Hunter's bond, Sic 'em, Evasion | unchanged (shared kinds, spells, Wayfarer picks: #2793) |
| 12 | Rapid shot | **removed** |
| 50 | Volley | **removed**: Marksman 80 for anyone |
| 60 | Master hunter | its `favoured_prey` line cut (#3145); the bow and crossbow threat stays |

Skills and kit unchanged (`classes/07-ranger.toml:6`).

**Stalker's eye stays the ranger's.** The owner on #776 (2026-11-01): *"Stalker's eye goes to
rangers free at a low empty level (not pickable)"*. `sees_unaware` is not ranger-only
(`profane/many_eyed.toml:10`, `deep_eyed.toml:12`).

**The Witch's familiar (#2979)** needs no change: Pack tactics and Sic read only the companion
(`world/allies/pack.rs:36`), and a familiar is not one (`world/allies/companion.rs:56-62`).

## 5. Slices (test-first), after #3017

Quarry is in none of them (cut, #3145). Two slices, so that each PR stays small:

1. **Volley a Marksman weapon ability.** Red: `use:volley:X,Y` by a commoner with Marksman 80 and
   the stamina looses the volley's shots (today refused: no Volley). Then the talent, its row in
   the ranger's table and `ClassActive::Volley` go.
2. **Focus removed.** After 1. Red: a resource `focus` is unknown to the loader. Then delete Rapid shot, Steady hand, the suffix (Onrǣs to `tireless=4`), the
   crystals' entries and Focus; `focus_tests.rs` goes with its code.

May move: `abilities-menu-sic` (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs`), runs
with `levelup:auto`, `crates/ascmearc-core/tests/action_fuzz.rs` (`"volley"`). No golden.

Docs: `docs/dev/resources.md`, `progression.md`; wiki `focus.md` (deleted), `class-ranger.md`,
`resources.md`, `affixes.md`, `wiki/TERMS.md`, the weapon-abilities table (generated); en and fi
lang (`data/talent`, `lexicon`). Saves are pinned per version: no shim.

## 6. Owner questions: decided

The owner, 2026-12-06: *"do as recommended with ranger"*. Each recommendation is taken; none
conflicts with an owner ruling on the PR (the one quoted, #776's "not pickable", is kept in §4).

1. **Quarry as its own clean-slate design issue?** It was split out to #3128, then **cut,
   #3145**.
2. **Volley at Marksman 80 or 100?** **80**: 100 is the ladder's top, kept free.
3. **Rapid shot deleted, not moved?** **Deleted**: Marksman's speed curve already does it for
   anyone. A ranger loses 10 % off shots at level 12.
