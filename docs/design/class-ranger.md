# The Ranger enhances shared systems (#2800)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974), Ascetic (#2977), Witch (#2979) and Wizard (#2980) designs use:
a class thing that the code already keys to a talent, not to the class, becomes a pickable talent
in data, and the class table still grants it early. Talents are chained so no pick is dead.
Written against `origin/main` at 83fd07586. Nothing here is built.

**Machinery added, under the recommendations:** **1 match arm**, Volley in the one
`Source::Talent` arm the siblings share (§2.3). The rest is four talent files' `tree`, `granted`
and `needs`, with docs, wiki and tests. **Removed:** nothing.

## 1. What is exclusive today

The table is `classes/07-ranger.toml:29-46`: 16 rows. The companion's talents (Pack tactics,
Hunter's bond, Sic 'em, and Wild kinship's full share) were opened to anyone by #2793 (PR #2832)
and are not in scope.

| Rows | Why they are already shared, or stay the ranger's |
|---|---|
| Barkskin, Nightsight, Water walking | spells, each with a scroll (`objects/scroll_of_{barkskin,nightsight,water_walking}.toml`), so learned on its school like any spell |
| Tracker, Evasion | Tracker is `listen` and `notice` (`talents/tracker.toml:7-10`), shared kinds; Evasion is the Finesse pick (`talents/evasion.toml:4,6`) |
| Pack tactics, Hunter's bond, Sic 'em, Wild kinship | Wayfarer picks on Handle animal, or the same kind as Beast-bond (`talents/beast_bond.toml:11`) |
| **Fletcher** (1) | enhancer: anyone with Woodcraft fletches (`recipes/woodcraft/`); the talent makes it faster and more (`talents/fletcher.toml:10`). Stays |
| **Animal companion** (1) | enhancer: anyone tames a companion (Handle animal's Tame, `docs/dev/companion.md` "Taming"); the ranger starts with one, `tame +2`, flank +1 (`talents/animal_companion.toml:11`). Stays |
| **Favoured prey** (1), **Master hunter** (60) | enhancer of melee and missile blows. Anyone has the twin, Sworn foe (`talents/sworn_foe.toml`, Weaponcraft, no needs). Stays (§3) |

What is left is the ranger's own mechanic:

| Talent (level) | Exclusive because | Read where |
|---|---|---|
| **Rapid shot** (12) | `tree = "class"`, `granted`; its `grants_resource` is the only way to hold **Focus** (`talents/rapid_shot.toml:4-10`) | `World::rapid_shot` (`world/classes/focus.rs:40-55`), from `fire` (`world/combat/shoot.rs:140`) |
| **Volley** (50) | `tree = "class"`, `granted`; pays 6 Focus (`talents/volley.toml:4-8`) | `world/classes/volley.rs:43-94` |
| **Steady hand** (pick) | `needs = { class = "ranger", level = 12 }` (`talents/steady_hand.toml:6`), the one class lock left (`grep -rl 'class = "ranger"' assets/data`: only it) | `resource_rate` on focus |
| **Stalker's eye** (2) | `tree = "class"`, `granted` (`talents/stalkers_eye.toml:5-6`) | `perception/actors.rs:92` |

**None of this code checks the class.** Each place reads `talent_mods`:
- Rapid shot: `focus.rs:46-47`; Volley: `volley.rs:46` and `content.class_active`, which finds
  the active by its effect among all talents (`content/access_character.rs:74-78`); the menu
  lists it for any holder (`ability.rs:695`, `class_ability.rs:138-150`).
- A picked talent runs `class::hand_out` (`world/character/talent.rs:375`), which holds its
  `grants_resource` pool, full (`world/classes/class.rs:36`, `focus::hold`).
- `git grep '"ranger"' crates/*/src` finds no rule, only a test and the kit's scroll count
  (`kit.rs:848`).

Dead elsewhere because Focus is the ranger's alone: the **of Steadiness** suffix (Focus max,
`affixes/of_steadiness.toml:5`) and Fēolaga's Quarry power, which pays Focus only to one who
holds it (`uniques/feolaga.toml:19`; `world/allies/quarry.rs:14-15`).

Attack speed (#2846-#2849, on main) leaves Rapid shot as it is: its 10 % is taken after the pool,
paid per shot (`docs/design/attack-speed.md:307,439`).

## 2. The change

### 2.1 Rapid shot, Volley and Steady hand: a Weaponcraft line on Focus

| Talent | `tree` | `needs` | Why this gate |
|---|---|---|---|
| Rapid shot | weaponcraft | `any_weapon_skill = { roles = ["launcher"], value = 30 }, level = 12` | Deadly aim's gate (`talents/deadly_aim.toml:6`): it works only for `fire` with a launcher (`shoot.rs:97-140`). Level 12 is the ranger's row, so a ranger is granted it before it could be picked |
| Volley | weaponcraft | `talents = ["rapid_shot"], level = 25` | without Focus it is never usable (`ability.rs::short_of`, `:1530`), so it chains on the pool's talent. Level 25 as the Warrior's Whirling charge (#2974 §4) |
| Steady hand | weaponcraft (as now) | `talents = ["rapid_shot"], level = 12` | in place of `class = "ranger"`, as #2973 does for Battle trance and #2977 for Inner calm |

Each drops `granted`; the ranger's table keeps its rows. A granted talent skips `needs`
(`class::grant`, `class.rs:64`). A ranger who picked Volley between 25 and 49 gets a pick back at
50 (`class::held_already`, `class.rs:90`).

Weapon skills are anyone's: a skill not held appears at 1 when marked
(`world/character/background.rs:135`, #2840), so any archer, crossbowman or slinger reaches 30 by
shooting.

### 2.2 Stalker's eye (Q1)

**A (recommended):** a Shadow pick again, `tree = "shadow"`, drop `granted`,
`needs = { either = { skills = { spot = 20, stealth = 20 } } }` (`either`: "any one of what it
asks", `talents/README.toml:51-53`; in use by `chest_wise`, `treasure_hunter`). The table keeps it
at 2. Spot or Stealth 20: it is a sneak-attacker's and a watcher's tool (its `systems`, `awareness`
and `sneak_attack`). Spot is held by the ranger and thief (`2d6+10`), sometimes the berserker, bard
and druid, and elves, half-elves and drow; Stealth by the thief, sometimes the ranger and ascetic,
and halflings, goblins, drow, duergar and ratfolk; both by some backgrounds
(`background/03-childhood.toml:83,100`, `04-youth.toml:164,191`). All skills are trained-only
(`skills.toml:4-6`), so a gate on one alone would shut most classes out.

### 2.3 The menu group (the 1 arm)

Volley is an `Ability::Class` active, so the menu files it under **Class** for anyone
(`ability.rs:945`). It joins the one shared arm, ending as
`Ability::Class(ClassActive::Rage | Charge | Cackle | Knock | Scribe | Volley) => Source::Talent`,
beside Sic 'em's Ally arm (`ability.rs:943-944`) and Second wind's (`:962`). Whichever sibling
slice lands first adds the arm; the others widen it.

## 3. What stays the ranger's, and why

The ranger keeps its top enhancers, as the thief keeps Improved sneak attack and Master thief
(`classes/08-thief.toml:40,43`):
- **Fletcher** and **Animal companion**: stronger versions of shared Woodcraft and Tame.
- **Favoured prey** and **Master hunter**: the bonus against the most-killed kind. Anyone gets the
  same bonus against a chosen kind from Sworn foe. A second pickable twin would only crowd the
  Weaponcraft list. Pack tactics already says "if you have one" (`talents/pack_tactics.toml:9`).
- Rapid shot, Volley and Stalker's eye at levels 12, 50 and 2, free and without the gates.

**Overlap with the Witch's familiar (#2979).** It opens Familiar at Handle animal 20, level 6. The
ranger (Handle animal `2d6+10`) can reach it and keep a familiar beside its companion; two kept
beasts already work (`docs/dev/companion.md` "Kept beasts"). No double count: Pack tactics, Hunter's
bond and Sic read only the companion (`world/allies/pack.rs:36`, `World::companion`), and a
familiar is not one (`world/allies/companion.rs:56-63`). Nothing to change here.

## 4. What each player gains

- **Any archer, crossbowman or slinger** at launcher 30 and level 12: Focus and quicker shots,
  then Steady hand, and Volley from 25. The of Steadiness suffix and Fēolaga's Quarry start doing
  something for them.
- **Any watcher or sneak** at Spot or Stealth 20 (Q1 A): sees who has not noticed them.
- **The ranger**: unchanged. All four at their levels, free, with no gate.

## 5. Owner choices

**Q1. Stalker's eye.** The owner took it off the pick lists in #788 (the #776 review's cull: given
free to the ranger rather than picked).
- **A. A Shadow pick at Spot or Stealth 20, the ranger granted it at 2 (recommended).** Data only.
  It follows the epic over #788.
- B. A Spot benefit: anyone trained in Spot sees it from a value, no pick. Machinery: one
  `benefit` effect (`skills/spot.toml:16-19`), one read beside `perception/actors.rs:92`, one wiki
  line. This is the issue's idea, and it answers #788's "not worth a pick".
- C. Keep it the ranger's own. The kind is reachable otherwise only through two dire profane gifts
  (`profane/many_eyed.toml:10`, `deep_eyed.toml:12`).

**Q2. The Focus pool.**
- **A. Keep Focus, held by whoever picks Rapid shot (recommended).** As #2973 keeps Rage and #2977
  keeps Ki.
- B. Fold it into stamina (the issue's idea). Data, but every shot under Rapid shot would drain the
  pool that the bow actives (Gap shot, Piercing shot, Pinning shot, Hunter's shot, Point blank)
  are paid from, and Steady hand would speed every stamina user. Also removes the Focus resource,
  the of Steadiness suffix's target, Fēolaga's power, `focus.md` and their en and fi lines.

## 6. Slices (each test-first)

1. **Rapid shot, Volley, Steady hand pickable; the arm** (§2.1, §2.3). Red today, each one thing,
   by `may_take` on a rigged `Candidate`, as `world/allies/handle_animal_tests.rs:93-126` does:
   - `rapid_shot_is_taken_by_a_commoner_with_a_launcher_at_30_and_holds_focus` (red: `Granted`);
   - `volley_is_unmet_without_rapid_shot` (red: `Granted`, asserts `Err(Refusal::Unmet(_))`);
   - `steady_hand_needs_rapid_shot_not_the_ranger` (red: a thief with Rapid shot is refused).
     Replaces `resource_talent_tests.rs:210-211`, whose premise (the class) goes;
   - `a_picked_volley_is_listed_under_talent` (red: `Source::Class`).
2. **Stalker's eye pickable** (Q1 A). Red: `stalkers_eye_is_a_shadow_pick_at_spot_or_stealth_20`.
   `class_rogue_tests.rs:338-340` (`assert!(eye.granted)`, "Nobody picks it") goes; the rest of
   `a_ranger_gains_stalkers_eye_at_level_two` stays as the ranger's guard.

**Tests and snapshots that may move:** `crates/ascmearc-core/tests/action_fuzz.rs:111` (`"volley"`,
should not); runs that use `levelup:auto` over the talent book (`focus_tests.rs:28`,
`class_rogue_tests.rs`, and level-up screen snapshots under `crates/ascmearc/src/ui/snapshots/`),
as #2832 met; regenerate and read the diff. No screen snapshot names the four talents. No golden
shows a talent or the menu.

**Data**: the four talent files; the comments in `classes/07-ranger.toml:24-28`,
`resources.toml:62` ("The ranger's focus") and the headers of `focus.rs:1` and `volley.rs:1`.

**Language**: no en or fi line moves; no description says "ranger"
(`assets/lang/fi/data/talent.toml:916-917,1108-1109,1117-1118,1306-1307` keep their hashes).
`cargo xtask lang --check --strict fi`.

**Wiki**: generated, Rapid shot and Volley move to `talents-fighting.md`, Stalker's eye to
`talents-exploring.md` (`xtask/src/wiki/talents.rs:56-57`); the class levels stay. By hand:
`class-ranger.md:22-23,48-55`, `focus.md:3-12` (anyone with Rapid shot), `resources.md:33,84`,
`affixes.md:50-51`, `sneak-attacks.md:104`, `skill-uses.md:48`, `talents.md:123`, `TERMS.md:45`
("a class's own pool"). Links into `class-ranger.md#talent-rapid-shot`, `#talent-volley` and
`#talent-stalkers-eye` repoint (`--check-links`). No `> **Example:**` box names them.

**Docs**: `docs/dev/progression.md:30,34,64,132,586`, `resources.md:21-27`, `surprise.md:33,249`,
`screens.md` (Volley under Talent). **Spec**: none; `spec/10-combat.md:68` names no class.

Saves are pinned per version: no shim. A saved ranger keeps its talents by id.

**With the Bard (#2795, in design now).** Any bard active that moves joins the same
`Source::Talent` arm. No shared data.
