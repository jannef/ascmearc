# The Ranger enhances shared systems (#2800)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974), Ascetic (#2977), Witch (#2979) and Wizard (#2980) designs use:
a class thing that the code already keys to a talent, not to the class, becomes a pickable talent
in data, and the class table still grants it early. Talents are chained so no pick is dead.
Written against `origin/main` at 83fd07586. Nothing here is built.

**Machinery added:** **1 match arm**, Volley in the one `Source::Talent` arm the siblings share,
and **1 wiki-generator line**, Volley in the abilities table's "who has it"
(`xtask/src/wiki/abilities.rs:45,346-375`, `class_holders`) (§2.3). The rest is three talent files'
`tree`, `granted` and `needs`, with docs, wiki and tests. **Removed:** nothing.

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
| Rapid shot | weaponcraft | `any_weapon_skill = { roles = ["launcher"], value = 30 }, level = 12` | Deadly aim's gate without its Dexterity (`talents/deadly_aim.toml:6`): it works only for `fire` with a launcher (`shoot.rs:97-140`). Level 12 is the ranger's row, so a ranger is granted it before it could be picked |
| Volley | weaponcraft | `talents = ["rapid_shot"], level = 25` | without Focus it is never usable (`ability.rs::short_of`, `:1530`), so it chains on the pool's talent. Level 25 as the Warrior's Whirling charge (#2974 §4); 25 is no pick level (`experience.toml` `talent_every = 3`), so the first chance is 27 |
| Steady hand | weaponcraft (as now) | `talents = ["rapid_shot"]` | in place of `class = "ranger", level = 12`; Rapid shot asks level 12 itself. The sibling drafts #2973 (Battle trance) and #2977 (Inner calm) do the same |

Each drops `granted`; the ranger's table keeps its rows. A granted talent skips `needs`
(`class::grant`, `class.rs:64`). A ranger who picked Volley between 27 and 48 gets a pick back at
50 (`class::held_already`, `class.rs:86-108`).

Weapon skills are anyone's: practice marks one not held, and it appears at value 1
(`World::mark_weapon`, `world/character/skill_roll.rs:309-317`, from `practise_at`,
`world/combat/fight.rs:1274`; #2840). So any archer, crossbowman or slinger reaches 30 by shooting.

### 2.2 Focus stays a pool

Focus stays, held by whoever picks Rapid shot. Once anyone can reach it, the epic's goal is met,
and this is the smallest change. The sibling drafts keep Rage (#2973) and Ki (#2977) the same way.

**Not taken.** The issue's idea was Volley and Rapid shot as Marksman/bow weapon abilities on
stamina. That is new weapon-active machinery: a multi-shot kind, its payment and its aiming, as
#2974's review found for Charge. A smaller variant, keeping the talents and repointing their
resource to stamina, would make every Rapid shot drain the pool that the bow actives (Gap shot,
Piercing shot, Pinning shot, Hunter's shot, Point blank) are paid from, and Steady hand would
speed every stamina user.

### 2.3 The menu group and the wiki line

Volley is an `Ability::Class` active, so the menu files it under **Class** for anyone
(`ability.rs:945`). It joins the one shared arm, ending as
`Ability::Class(ClassActive::Rage | Charge | Cackle | Knock | Scribe | Volley) => Source::Talent`,
beside Sic 'em's Ally arm (`ability.rs:943-944`) and Second wind's (`:962`).

The abilities table's "who has it" for a class active is `class_holders`
(`xtask/src/wiki/abilities.rs:45,346-375`). It reads only the race and class tables, so without a
change Volley's row would still say "rangers from level 50". It gains the pick, as #2979's review
asked for Charge, Cackle and Call familiar. **Whichever sibling slice lands first adds both the arm
and the generator line; the others widen them.**

## 3. What stays the ranger's, and why

The ranger keeps its top enhancers, as the thief keeps Improved sneak attack and Master thief
(`classes/08-thief.toml:40,43`):
- **Fletcher** and **Animal companion**: stronger versions of shared Woodcraft and Tame.
- **Favoured prey** and **Master hunter**: the bonus against the most-killed kind. Anyone gets the
  same bonus against a chosen kind from Sworn foe. A second pickable twin would only crowd the
  Weaponcraft list. Pack tactics already says "if you have one" (`talents/pack_tactics.toml:9`).
- **Stalker's eye** (Q1): unchanged, the ranger's own at level 2.
- Rapid shot and Volley at levels 12 and 50, free and without the gates.

**Overlap with the Witch's familiar (#2979).** It opens Familiar at Handle animal 20, level 6. The
ranger (Handle animal `2d6+10`) can reach it and keep a familiar beside its companion; two kept
beasts already work (`docs/dev/companion.md` "Kept beasts"). No double count: Pack tactics, Hunter's
bond and Sic read only the companion (`world/allies/pack.rs:36`, `World::companion`), and a
familiar is not one (`world/allies/companion.rs:56-63`). Nothing to change here.

## 4. What each player gains

- **Any archer, crossbowman or slinger** at launcher 30 and level 12: Focus and quicker shots,
  then Steady hand, and Volley from 27. The of Steadiness suffix and Fēolaga's Quarry start doing
  something for them.
- **The ranger**: unchanged. Its rows at their levels, free, with no gate.

## 5. Owner choice

**Q1. Stalker's eye.** The owner's verdict on the #776 review (2026-11-01): *"Stalker's eye goes
to rangers free at a low empty level (not pickable)"*; #788 carried it out. The cull's reason was
#776's point 8: it gives information only.
- **C. Keep it the ranger's own (recommended).** No change. The kind is reachable otherwise only
  through two dire profane gifts (`profane/many_eyed.toml:10`, `deep_eyed.toml:12`).
- B. A Spot benefit (the issue's idea, #2800: "Stalker's eye as a Spot benefit"): anyone trained in
  Spot sees it from a value, with no pick, so it does not clash with "not pickable". Machinery: one
  `benefit` effect (`skills/spot.toml:16-19`), one read beside `perception/actors.rs:92`, one wiki
  line. Spot is trained-only (`skills.toml:4-6`): the ranger and thief, by chance the berserker,
  bard and druid, the bard at 25 by Jack of all trades (`world/classes/jack.rs:35`), elves,
  half-elves and drow, and some backgrounds (`background/03-childhood.toml:83`,
  `04-youth.toml:191,208`).
- A. A Shadow pick at Spot or Stealth 20. This **reverses the owner's 2026-11-01 "not pickable"**,
  so it is listed only for completeness.

## 6. Slice (test-first)

**Rapid shot, Volley, Steady hand pickable; the arm and the wiki line** (§2.1, §2.3). Red today,
each one thing, by `may_take` on a rigged `Candidate`, as `world/allies/handle_animal_tests.rs:93-126`
does:
- `rapid_shot_is_taken_by_a_commoner_with_a_launcher_at_30` (red: `Granted`). The pool on a pick
  is `class::hand_out` (`class.rs:36`), class-blind and already tested;
- `volley_is_unmet_without_rapid_shot` (red: `Granted`; asserts `Err(Refusal::Unmet(_))`);
- `steady_hand_needs_rapid_shot_not_the_ranger` (red: a thief with Rapid shot is refused).
  The lines `resource_talent_tests.rs:210-211` stay green (a ranger at 12 holds Rapid shot, a thief
  lacks it). They sit in `the_resource_talents_need_their_class_and_level`, which #2973 and #2977
  also edit: the later slice rebases;
- `a_picked_volley_is_listed_under_talent` (red: `Source::Class`).

**Tests and snapshots that may move:**
- `abilities-menu-sic` (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs:77-85`): a human
  ranger at `xp:60000000 levelup:auto` holds Volley, which the arm moves from the Class group to the
  Talent group (`ability.rs:191-218`), and its message line shows the picks `levelup:auto` made.
- other runs that use `levelup:auto` over the talent book (`focus_tests.rs:28`,
  `class_rogue_tests.rs`), as #2832 met. Regenerate and read the diff.
- `crates/ascmearc-core/tests/action_fuzz.rs:111` (`"volley"`), which should not move.
No golden shows a talent or the menu.

**Data**: the three talent files; the comments in `classes/07-ranger.toml:24-28`,
`resources.toml:62` ("The ranger's focus") and the headers of `focus.rs:1` and `volley.rs:1`.

**Code**: `ability.rs` (the arm), `xtask/src/wiki/abilities.rs` (`class_holders`).

**Language**: no en or fi line moves; no description says "ranger"
(`assets/lang/fi/data/talent.toml:916-917,1117-1118,1306-1307` keep their hashes).
`cargo xtask lang --check --strict fi`.

**Wiki**: generated, Rapid shot and Volley move to `talents-fighting.md`
(`xtask/src/wiki/talents.rs:56-57`), and Volley's abilities row names the pick; the class levels
stay. By hand: `class-ranger.md:22-23,48-55`, `focus.md:3-12` (anyone with Rapid shot),
`resources.md:33,84`, `affixes.md:51`, `talents.md:123`, `TERMS.md:45` ("a class's own pool").
Links into `class-ranger.md#talent-rapid-shot` and `#talent-volley` repoint (`--check-links`). No
`> **Example:**` box names them.

**Docs**: `docs/dev/progression.md:30,34,64,586`, `resources.md:21-27`, `screens.md` (Volley under
Talent). **Spec**: none.

Saves are pinned per version: no shim. A saved ranger keeps its talents by id.

**With the Bard (#2795, in design now).** Any bard active that moves joins the same
`Source::Talent` arm and generator line. No shared data.
