# The Priest and the Paladin enhance shared systems (#2796, #2799)

Part of #2791. The thief is the model (`docs/design/thief.md`), and the method is the siblings'
(#2973, #2974, #2977, #2979, #2980, #2983, #2984, #2988, #2989, #2990, #2991): a class thing the
code already keys to a talent, not to the class, becomes a pickable talent in data, the class
table still grants it, and each pick is gated at the table's level. One document covers both
classes, because they share the faith machinery and the owner's direction names them together.
Written against `origin/main` at b1f5ddfa5, after the faithless design was built
(`docs/design/faithless-priest-paladin.md`). Nothing here is built. Paths are under `assets/data/`
and `crates/ascmearc-core/src/` unless given in full.

**Machinery added:**
1. **One need kind**, `Need::Side`, made from the talent's existing `side` (§2.2), so a sided talent
   is never a dead pick. Its parts are a variant, its message arm, one load line, one `Candidate`
   field and one `meets` arm, plus 2 language lines (en, fi).
2. **Two effect kinds**, the owner's two enhancers (§2.4): `prayer_price` and `piety_gain`. Each is
   a `FaithEffect` variant with its field, its `add` arm, its wiki text and one read.
3. The siblings' shared **`Source::Talent` menu arm** and **`class_holders` line** (§2.3), widened.

**Data:** two new talent files (Ordained, Anointed) and edits to eight others. **Removed, under
Q1 B (recommended):** Retribution and Sanctuary, with their code.

## 1. What the two classes have today

The priest's table is `classes/03-priest.toml:36-47` (10 rows) and the paladin's is
`classes/06-paladin.toml:30-46` (15 rows). Every row is a talent with `tree = "class"` and
`granted = true` (line 4-5 of each file). `git grep '"priest"\|"paladin"' crates/*/src` finds no
rule that reads the class, only tests and the `only`/`races_not` lists.

| Rows | Today | Verdict |
|---|---|---|
| Mend, Blessing, Cure wounds, Renewal, Silence, Rebuke, Benison (priest); Blessing, Brand, Unbinding (paladin) | `kind = "spell"`. Each spell has a scroll and so a grimoire (`objects/scroll_of_{mend,…,unbinding}.toml`, `grimoires.toml:1-12`) | **enhancers, no change**: the row is the spell known free (the Wizard's verdict, #2980 §1) |
| Divine grace, Purity of body, Bulwark (paladin) | passives of shared kinds: `disease_checks`, `status_eases` and `drain_checks` (also Dwarven resilience, Pure blood, Unbroken soul), `disease_immune` (also Spoken to), `protection` (eight other talents) | **enhancers, no change** |
| Avatar (paladin, 60) | `avatar` makes Lay on hands and Holy wrath stronger (`talent/faith.rs:24-26`) | **stays the paladin's capstone**, as the thief keeps Master thief (`classes/08-thief.toml:43`) |
| **Smite** (paladin, 1) and the zeal pool | `smite` and `grants_resource zeal` (`talents/smite.toml`); `resources.toml:117-125`; `world/classes/smite.rs` | **pickable** (§2.1) |
| **Lay on hands** (1), **Branding smite** (12), **Wrathful smite** (32), **Banishing smite** (50), **Holy wrath** (40) | zeal actives and one passive, all `side = "good"` | **pickable, chained to Smite** (§2.1) |
| **Consecrate** (priest 9, paladin 12), **Defile** (priest 9) | class actives, `side` good and evil (`talents/consecrate.toml:9`, `defile.toml:9`); faithless since #2811 | **pickable** (§2.1) |
| **Retribution** (paladin, 25) | a free smite when struck, paid in zeal by itself (`smite.rs:283-318`) | **removed** (Q1 B) |
| **Sanctuary** (priest, 50) | hallowed ground, `world/classes/sanctuary.rs` | **removed** (Q1 B) |

Already shared, now live for everyone: **Zealot**, a Grit pick that needs Smite
(`talents/zealot.toml:4,6`), and the Oath unique, which pays zeal for any holder
(`uniques/oath.toml:16-17`, `world/classes/oath_paid.rs:15-30`). Neither reads the class. Today
both are dead for anyone but a paladin.

**The code is keyed to the talent.** Smite, its modes, Lay on hands, the rite and Holy wrath read
`talent_mods(..).faith` (`talent/faith.rs:105-130`). An active is listed by `Ability::had_by`,
which checks `has_active` and `held_for` and never the class (`ability.rs:690-698`).
`Content::class_active` finds an active's talent by its effect in any tree
(`content/access_character.rs:72-78`). A picked talent is handed out like a granted one
(`world/character/talent.rs:375` → `class::hand_out`), so a picked Smite brings its zeal
(`world/classes/class.rs:36`, `focus::hold`).

## 2. The change

### 2.1 Pickable talents

Each talent below drops `granted` and gets a new `tree` and `needs`. Its `side` stays. The tables
keep their rows: `class::grant` takes a table row without its `needs` (`world/classes/class.rs:64-84`),
so the class still has each at its level, free. A pick made before the table's level gives a
pick back at that level (`held_already`, `class.rs:86-108`, #790).

| Talent | `tree` | `needs` | Table level |
|---|---|---|---|
| Smite | `might` | `stats = { presence = 13 }, level = 3` | paladin 1 |
| Lay on hands | `vigour` | `talents = ["smite"], level = 3` | paladin 1 |
| Branding smite | `might` | `talents = ["smite"], level = 12` | paladin 12 |
| Wrathful smite | `might` | `talents = ["smite"], level = 32` | paladin 32 |
| Holy wrath | `might` | `talents = ["smite"], level = 40` | paladin 40 |
| Banishing smite | `might` | `talents = ["smite"], level = 50` | paladin 50 |
| Consecrate | `spellcraft` | `either = { skills = { abjuration = 20, restoration = 20 } }, level = 9` | priest 9, paladin 12 |
| Defile | `spellcraft` | as Consecrate | priest 9 |

**Why these gates.**
- **Smite: Presence 13.** Smite aims by Presence (`talents/smite.toml:8`, `aim = "presence"`), and
  zeal's maximum grows with it (`resources.toml:121`). A stat is not trained-only, so anyone may
  grow into it. The form exists already: 5 talents ask for a stat of 13
  (`needs = { stats = { willpower = 13 } }`, …). **Level 3, not 1:** level 1's picks are the
  creation picks, and the background story, which moves alignment, comes after them
  (`world/mod.rs:839-840`, `docs/dev/progression.md:398`). Level 3 is the first level pick
  (`experience.toml:74`).
- **The smite line needs Smite.** Every row of it spends zeal or adds to Smite's blow, and only
  Smite grants zeal, so no pick is dead. Holy wrath spends no zeal, but it is the same holy
  fighter's passive, and the chain keeps the line together.
- **The rite: Abjuration or Restoration 20.** Abjuration is "Spells that ward and bless: … magic
  undone" (`skills/abjuration.toml:4`). Restoration heals and mends. They are the two schools of
  blessing. Both are trained-only (`docs/dev/skills.md:390`). The priest (`2d6+10` each), the
  paladin (`2d4+4` each), the wizard (Abjuration `2d4+4`), the druid and the bard (Restoration)
  train them (`classes/*.toml`, `skills`). The rite costs 15 mana (`consecrate.toml:7`), which
  they all have. `either` with two keys of one table is the existing form
  (`needs = { either = { stats = { willpower = 11, dexterity = 12 } } }`). Level 9 is the
  priest's row. A paladin may pick it at 9 and gets the pick back at 12.

### 2.2 The side need: no dead picks

Today a sided talent is offered whatever the alignment: `may_take` and `unmet` never read `side`
(`talent.rs:652-713`). A neutral or evil warrior could pick Smite and hold nothing, because
`held_for` is false (`content/talent.rs:1158-1160`). The fix is one need kind, made from `side`,
so the data says it once:

- `Need::Side(Alignment)` (`content/talent.rs:850-890`), pushed onto `needs` where the talent is
  loaded from its `side` (`content/talent.rs:1804`).
- `Candidate` gains the alignment score, filled in `Candidate::player` from `actor.alignment`
  (`talent.rs:506-550`). Its `meets` arm uses the rule of `Actor::leans`
  (`world/turn/actor.rs:386-392`): 1 or more is good, −1 or less is evil. Without the alignment
  rules, every side is met.
- Its message arm and two lines, `talent_needs_good` and `talent_needs_evil` ("to lean to good",
  "to lean to evil"), in `assets/lang/en/messages/character.toml` beside `talent_needs_lucky`
  (`:161`), and in fi.
- The Talents screen and the wiki's needs column then show it like any other need
  (`xtask/src/wiki/talents.rs:458-482` reads `def.needs`).

A table grant still ignores needs, so a paladin at 0 holds Smite but cannot use it, as today. A
character who turns after the pick keeps the talent, held but not had, as today
(`content/talent.rs:1139-1143`).

### 2.3 The menu group and the wiki line

The actives would sit under **Class** for anyone (`ability.rs:944-945`). They join the one shared
arm, which ends as
`Ability::Class(ClassActive::Rage | Charge | Cackle | Knock | Scribe | Volley | MakeDo | FieldForge | Rig | Smite | BrandingSmite | WrathfulSmite | BanishingSmite | LayOnHands | Consecrate | Defile) => Source::Talent`.
After this, no priest or paladin active remains under Class. `class_holders`
(`xtask/src/wiki/abilities.rs:344-348`) reads only the race and class tables, so it gains "anyone
who takes it" for a talent outside the class tree, as #2979's review asked. **Whichever sibling
slice lands first adds both the arm and the generator line, and the others widen them.**

### 2.4 The owner's enhancers: Ordained and Anointed

**Neither exists yet.**
- The prayer's price is `price.at(score)` times the place's percent, and nothing else
  (`world/faith/pray.rs:343-348`).
- A deed adds its worth unchanged (`world/faith/piety.rs:79-82,116-141`).
- `FaithMods` has no field for either (`talent/faith.rs:105-130`).
- Gifts do not exist: "lets put a lid on the god gifts, we will have something but no need to
  implement anything yet" (owner, `docs/design/piety.md:73`).

The prayer's price is piety, and piety is what a gift will read. So "delay gifts less by asking
interventions" is a cheaper price.

The smallest form is two `FaithEffect` kinds in the faith talents' module, exactly as it says a
new one is added (`talent/faith.rs:4-7`), and two class talents granted at level 1. These are
class enhancers of shared systems, like the thief's Improved sneak attack:

| Talent | File | Effect | Read in |
|---|---|---|---|
| **Ordained** (priest, level 1) | `talents/ordained.toml`, `tree = "class"`, `granted` | `{ kind = "prayer_price", percent = 75 }`: "Your god asks less of you for each answered prayer." | `prayer_price` (`pray.rs:345-348`): `whole × place % × percent % `, rounded up as now. Several sources take the lowest |
| **Anointed** (paladin, level 1) | `talents/anointed.toml`, `tree = "class"`, `granted` | `{ kind = "piety_gain", percent = 25 }`: "Your god marks your good deeds the more." | `please_by` (`piety.rs:117-121`): a deed's worth above 0 gains `percent` more, rounded up. Kills go through it too (`please_kill`, `:87-102`). Sources add |

- **What Anointed counts: deeds only.** The price, heresy and losses are negative and stay
  whole. Worship (`worship.rs:82-84`) and offerings (`sacrifice.rs:159-165`) call `please_god`
  directly and are not counted. Worship has its own cap (`piety.toml` `[worship]`), and
  offerings are bought with gold. Counting them is the "not taken" line.
- **Rounding up.** Deed worths are small (1 to 10, `piety.toml:131-137`; `faiths/*.toml`), so
  rounding down would give +25 % of 1 as nothing. Rounding up gives 1 → 2, 2 → 3, 4 → 5,
  8 → 10. The wiki states the rule exactly. A remainder carried between deeds would be fairer,
  but it needs a saved field. It is not taken.
- **The numbers are data**: 75 and 25, the owner's "discount" and "some %". The two `percent`s
  are tuned in the talent files. Neither works without a faith, the same as the prayer itself.
- **Names.** "Ordained" and "Anointed" are unused (`git grep -i` over `assets/`); "Sworn" is
  taken (`sworn_foe.toml`).

### 2.5 The trim (Q1 B)

- **Retribution** goes:
  - its talent and its paladin row (`06-paladin.toml:40`);
  - `FaithEffect::Retribution` and `FaithMods::retribution` (`talent/faith.rs:62-65,95,121-123,180-`);
  - `World::retribution` and `is_retribution` (`smite.rs:277-318,324-326`);
  - its arm in the free-blow chain (`world/combat/fight.rs:746-748`, comments `:696,708,714`);
  - `Free::Retribution` (`world/combat/free_blow.rs:10,95,115-116,133,199,204,508`);
  - its resource check (`content/talent.rs:575`).

  Riposte stays the shared answer to a blow (`talents/riposte.toml`).
- **Sanctuary** goes:
  - its talent and its priest row (`03-priest.toml:46`);
  - `world/classes/sanctuary.rs` (223 lines) and its tests (293);
  - `ClassActive::Sanctuary` (`content/class.rs:535-537,584,616,716`; `ability.rs:1268,1424`;
    `class_ability.rs:93`);
  - `Spent::Sanctuary` (`world/mod.rs:169,752,1538`);
  - the level's `hallows` (`world/turn/level.rs:193,655`) and their fade
    (`world/turn/schedule.rs:540`);
  - `shuts_out`'s readers (`world/creatures/ai.rs:628`, `levels/stair_followers.rs:127`), the
    spawner's cell check (`creatures/spawn.rs:224`), the paces (`magic/mana.rs:73`,
    `health/status.rs:433`), and `break_hallow`'s callers (`combat/fight.rs:1033`,
    `magic/spell.rs:596`, `faith/dark_face.rs:100`);
  - the dumps (`dump/json.rs:414-420`, `dump/truth.rs:110`), the perception
    (`perception/truth.rs:116-124`), the look (`crates/ascmearc/src/ui/look.rs`, its "on hallowed
    ground"), and `tests/action_fuzz.rs:109`.

  The **sanctuary room effect** (`room_effects/040-sanctuary.toml`) is a different thing and
  stays.

## 3. What each player gains

- **A good fighter of Presence 13**, at level 3: Smite and zeal, then Lay on hands, the three
  smites, Holy wrath and Zealot, each a pick. The Oath unique starts to work for them.
- **A caster trained in Abjuration or Restoration**, at level 9: the rite of their side. With it
  they lift a cursed room, curse the ground, or make an altar old.
- **The paladin**: the whole holy line free on its levels, Avatar, and Anointed. A paladin with a
  faith climbs the bands faster.
- **The priest**: the rite and the spells free, and Ordained. Every answered prayer costs a
  quarter less piety, so a priest can ask for help more often and still keep a high standing.
- **Lost under Q1 B**: the priest's level 50 (Sanctuary) and the paladin's level 25 (Retribution)
  are empty rows.

## 4. The owner's words

The owner's words on #2811, recorded under "Owner decisions (2026-12-04)" in
`docs/design/faithless-priest-paladin.md:10-29` (PR #2919: "The owner's answers are written in"):
- *"just make all baseline abilities work regardless of faith. we go back to abilities being bound
  to good and evil. we will move religion specific stuff into gifts from god open to all classes.
  Basically we want to redesign stuff out of classes, not make them more convoluted. remember our
  goal. classes as backgrounds much like DCSS."*
- *"paladin and priest might have a little too many abilities in their classes going forward. we
  can just let them be whatever and remove troublesome ones. then we later give them something
  that lets them be better at religion for example. Priest gets discount on prayers (ie, delay
  gifts less by asking interventions) and paladins might have accelerated piety gain by some %"*
- *"actually, fuck it. let's be consistent. exactly 0 alignment gets neither."* §2.2's need keeps
  this.

On the prayer's price, the owner said (`docs/design/piety.md:71`): *"lets make prayer cost a little
piety too."*

#2791's line "go the thief's way … a class only enhances them a little" is the integrator's record
of the owner, not the owner's words. The issues' own ideas (the rite as a prayer use; zeal as a
faith's gift by band) predate the faithless build. Both are dropped: the rite needs no faith now,
and gifts are not to be built yet (`piety.md:73`).

## 5. Owner choice

**Q1. Which abilities go ("remove troublesome ones")?**
- A. None. Retribution becomes a Might pick (`talents = ["smite"], level = 25`), and Sanctuary a
  Spellcraft pick (`skills = { abjuration = 50 }, level = 50`). This is data only, and the classes
  keep every row.
- **B. Remove Retribution and Sanctuary (recommended).** These are the two whose rules reach
  furthest outside their own module:
  - Sanctuary changes how creatures move, spawn, summon, blink and follow up the stairs, how fast
    hit points and mana come back, the dumps and the look. That is about 25 sites in 20 files
    outside `sanctuary.rs` (§2.5).
  - Retribution spends zeal without the player choosing, so it competes with Lay on hands. It also
    adds a second free blow before Riposte (`fight.rs:746-748`).

  Hallowed ground is the kind of "religion specific stuff" the owner moves "into gifts from god",
  so it is the first candidate when gifts are designed. B reverses the "keep" rows the faithless
  design gave both (`faithless-priest-paladin.md`, "The trim"), which "remove troublesome ones"
  invites revisiting. B removes code; A only adds data.
- C. Remove Retribution only, and make Sanctuary a pick as in A.

**Decided without asking:**
- Avatar, Divine grace, Purity of body and Bulwark stay the paladin's (enhancers; §1).
- The spells stay (enhancers).
- Holy wrath is chained to Smite.
- Anointed counts deeds only, rounded up (§2.4).
- The enhancers' numbers are 75 and 25, in data.

## 6. Slices (test-first)

Order: S1 first; then S2, S3 and S4 in any order (S2 needs S1's side need). Under Q1 A or C, the
picks for Retribution and Sanctuary join S1 and S2, and S4 shrinks or goes.

**S1. The side need and the holy line.** Data: the §2.1 rows for Smite, Lay on hands, the three
smites and Holy wrath. Code: §2.2, and the arm and line of §2.3. Red first:
- `talent::tests::a_sided_talent_is_unmet_for_one_leaning_the_other_way`: `unmet` for
  Consecrate's def and a candidate at −1 holds `Need::Side(Good)`. Red: `unmet` reads no side.
- `a_good_warrior_with_presence_13_is_offered_smite_at_level_3` (`resource_talent_tests.rs`,
  its `pick` helper `:206-216`). Red: Smite is granted, so it is never offered.
- `a_warrior_at_0_is_not_offered_smite`. Red after the data edit, until the need.
- `a_warrior_who_picks_smite_holds_zeal`. Red: the pick is refused.
- `a_warrior_holding_smite_is_offered_lay_on_hands`. Red.
- `smite_is_in_the_talent_group`: `Ability::Class(ClassActive::Smite).source()`. Red: Class.

`resource_talent_tests.rs:216` ("holds no Smite") stays green for its own reason. The stale lines
fixed here:
- `spec/12-character.md:176` ("Holy gifts work only for the bands they name": no bands since
  #2811);
- `smite.rs:8` ("asked the bands (`World::answered`)", which is gone).

**S2. The rite pickable.** Data: Consecrate and Defile as in §2.1, and the §2.3 arm widened. Red:
- `a_good_wizard_with_abjuration_20_is_offered_consecrate_at_9`;
- `an_evil_druid_with_restoration_20_is_offered_defile_not_consecrate`;
- `consecrate_is_in_the_talent_group`.

**S3. Ordained and Anointed.** Code: §2.4's two kinds. Data: the two files and two table rows. Red:
- `pray_tests::ordained_takes_its_percent_off_the_price`: a priest of the Mynster at piety 1000
  prays away from an altar and pays `ceil(price.at(1000) × percent / 100)`, with the percent read
  from the talent. Red: the whole price is taken.
- `piety_tests::anointed_raises_a_good_deeds_worth_by_its_percent`: `please(Deed::PaidDebt)`.
- `piety_tests::anointed_leaves_a_bad_deed_whole`: `please(Deed::Theft)`. It is a guard, green
  only once the read is right.

**S4. The trim (Q1 B).** Code and data as in §2.5. Red:
`retribution_tests::a_struck_paladin_answers_with_no_free_smite` (a rigged hit on a level-25 good
paladin with zeal: no free blow, zeal unchanged). These tests go, with what they test:
- `world/creatures/retribution_tests.rs`;
- the Retribution cases of `world/classes/smite_wrath_tests.rs`;
- `world/classes/sanctuary_tests.rs`;
- Sanctuary's cases in `world/turn/light_tests.rs`, `world/levels/stair_followers_tests.rs` and
  `world/magic/caster_tests.rs` (read each: some are the room's).

**Snapshots** (not run; regenerate and read the diff):
- S1: `abilities-menu-class` (a paladin's Lay on hands, Smite, Branding smite and Consecrate move
  from Class to Talent).
- S1 and S2: the Talents screen cases (`talents-screen*`, `screen_snapshots/progression.rs`) and
  any level-up case at level 3 or more that lists offers (`level_up_free`, `level_up_talent`).
- S2: `abilities-priest-60`, `abilities-priest-dark-60`, `abilities-menu-spells` (Defile moves
  to Talent).
- S4: `abilities-priest-60` and `-dark-60` (Sanctuary goes).
- No core insta snapshot names the hallows or these talents. No replay uses `use:` for them
  (`git grep 'use:\(sanctuary\|smite\|consecrate\|defile\|lay_on_hands\)' tests`). No golden.

**Data comments**:
- `talents/README.toml` (the `side` field `:67`, the class actives list `:458-`);
- `classes/03-priest.toml:30-35` and `06-paladin.toml:27-29`;
- `resources.toml:110` ("The paladin's zeal");
- `uniques/oath.toml:2` ("The paladin's");
- `piety.toml:6-7` (stale: no class starts with piety since #2810, `piety.rs:72-73`);
- `prayer.toml:9-14` (the price comment: Ordained);
- `room_effects/040-sanctuary.toml` (the talent's mention only, S4).

**Docs**:
- `docs/dev/alignment.md:70-73,111` (the side need);
- `docs/dev/faith.md:181` and "The rite" (who holds it);
- `docs/dev/prayer.md:9,265` (Ordained; Sanctuary out);
- `docs/dev/piety.md` (Anointed);
- `docs/dev/progression.md:63,188` (the effect list; the Retribution row);
- `docs/dev/resources.md:177-188` (zeal anyone's; Retribution out);
- `docs/dev/combat.md:174-175`;
- `docs/dev/special-rooms.md:658-700` (the Sanctuary section goes);
- `docs/dev/status-effects.md:230`, `docs/dev/hunger.md:136`, `docs/dev/cli.md:1191`,
  `docs/dev/magic-items.md:910`;
- `docs/dev/screens.md` (the Talent group).

**Spec**:
- `spec/12-character.md:53-54` (the side is also a pick's need; "the paladin's zeal" becomes
  "zeal"), `:175-177`;
- `spec/10-combat.md:46` (Retribution out of the free blows);
- `spec/07-generation.md:116` ("Hallowed ground is a rite's sanctuary" goes).

**Language**:
- en and fi: the two need lines.
- Ordained and Anointed: the names and descriptions in the talent files, with fi in
  `assets/lang/fi/data/talent.toml` and `lexicon/talent.toml`.
- S4 removes:
  - fi `data/talent.toml:949,985` and `lexicon/talent.toml:267,277`, `lexicon/ability.toml:136`;
  - en and fi `messages/classes.toml`: `cannot_hallow_open_land`, `ground_already_hallowed`,
    `ground_hallowed`, `hallowing_fades`, `shop_not_sanctuary`, and the header comments `:2-3`;
  - `ui/look.toml:43-44,82-84` (the dark and the plain "hallowed" ground);
  - en `messages/combat.toml:115`, `shield_wrath` (and fi): Retribution is its only speaker
    (`free_blow.rs:508-509`).
- Run `cargo xtask lang --check --strict fi`.

**Wiki**:
- Generated:
  - the two class tables;
  - `talents-body.md` (Might and Vigour rows), `talents-mind.md` (Spellcraft);
  - the abilities table's "who has it" (`class_holders`);
  - `xtask/src/wiki/talents/faith.rs` (texts for `prayer_price` and `piety_gain`; Retribution's
    and Sanctuary's go);
  - `xtask/src/wiki/prayer.rs` (Sanctuary's mentions) and `xtask/src/wiki/mod.rs` (its two
    rows).
- By hand:
  - `class-paladin.md:66,82-85` (Retribution; the holy line anyone's; Anointed);
  - `class-priest.md:18,55` (Sanctuary; Ordained);
  - `zeal.md:16-18` (anyone with Smite; Retribution out);
  - `stances.md:56`;
  - `abilities.md:73-74` (the class abilities list);
  - `cursed-and-hallowed.md:89-100` (hallowed ground goes);
  - `prayer.md:178` (Sanctuary; Ordained's price);
  - `piety.md` (Anointed);
  - `TERMS.md:262`.
- Run `cargo xtask wiki --check-links`. Check the `> **Example:**` boxes that price a prayer
  (`cargo test -p xtask`).

**Saves** are pinned per version, so there is no shim. Ids are unchanged. A saved paladin with
Retribution, or a priest with Sanctuary, loads only under its own version. S3 and S4 change the
content fingerprint.

**With the siblings.** The `Source::Talent` arm and `class_holders` are shared (§2.3). The side
need is new and serves only sided talents, which only these two classes hold today.
