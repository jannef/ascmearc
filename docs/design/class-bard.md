# The Bard enhances shared systems (#2795)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974), Ascetic (#2977), Witch (#2979) and Wizard (#2980) designs use:
a class thing that is already a talent, read by the talent and not by the class, becomes a
pickable talent in data, and the class table still grants it early. Written against `origin/main`
at 83fd07586, after the songs moved to the Music skill (#2792, merged as #2837). Nothing here is
built. Revised after the design review on PR #2984: Jack excepts the two spell-learning skills
too, the bard trains Evocation, and Throw your voice's gate is level 32. Paths are under `assets/data/` and `crates/ascmearc-core/src/` unless given in full.

**Machinery added: one menu arm** (Throw your voice joins the Talent group, `ability.rs:961`), and
one test line that names that group's first entry (`ability.rs:1578`). Everything else is four
talent files' `tree`, `granted` and `needs`, Jack of all trades' `except`, one skill on the
bard's table (Evocation, §2.2), and the docs, wiki and
tests that go with them. **Removed:** nothing.

## 1. What is exclusive today

The bard's table has 13 rows (`classes/02-bard.toml:33-47`). After #2792, 9 of them already sit
on shared systems:

| Rows | Shared system | Why it is an enhancer, not a lock |
|---|---|---|
| Mend (1), Mesmerise (16), Thunderclap (25), Bind (32), Sense the quick (40) (`kind = "spell"`) | spells | each has a scroll (`objects/scroll_of_{mend,mesmerise,thunderclap,bind,sense_the_quick}.toml`), so each has a grimoire (`grimoires.toml:1-7`). The row is the spell known for free |
| Fast healer (12) | Vigour | the pickable Vigour talent (`talents/fast_healer.toml:4-6`), granted without its `needs` (`world/classes/class.rs:64-84`) |
| Practised feint (12) | Bluff's feint | +4 to the feint everyone trained in Bluff makes (`rules/feint.toml:3-12`). The thief gets it too (`classes/08-thief.toml:36`). The thief design §4.2 decided it stays a class enhancer |
| Rousing song (18), Virtuoso (60) | Music's songs | anyone trained in Music sings (`rules/songs.toml:4-8`). These two make the songs cheaper and stronger. #2795 itself keeps them as the bard's (its table "adds Virtuoso and a cheaper Inspire"). They are the bard's top enhancers, as the thief keeps Lurk and Master thief |

Four rows are the bard's alone. Each is a talent (`tree = "class"`, `granted = true`), so no one
else may take it (`talent.rs:671-673`, `Refusal::Granted`). Each is read through the talent, never
through the class:

| Mechanic (level) | Data | Code, keyed to the talent |
|---|---|---|
| **Travelled hands** (6): every weapon skill and style below 10 rises to 10 | `talents/travelled_hands.toml:4-9` (`weapon_values { to = 10 }`; the warrior's Armour drill uses the same kind, `armour_drill.toml:8`) | `class::hand_out` → `raise_values` (`world/classes/class.rs:37-41,47-59`). A pick runs `hand_out` too (`world/character/talent.rs:375`) |
| **Jack of all trades** (25): every skill you lack is taken up at 1d4+1 | `talents/jack_of_all_trades.toml:5-8` (`take_up_skills`, no `except`) | `World::take_up_skills` (`world/classes/jack.rs:16-40`), from a grant (`class.rs:130`), a pick (`talent.rs:376`) and a boon (`world/fixtures/boons.rs:208`) |
| **Throw your voice** (32): a voice sounds where you choose | `talents/throw_voice.toml:4-7` (`throw_voice`) | `Ability::had_by` (`ability.rs:735`, `talent_mods(..).stealth.throw_voice`), which `world/turn/voice.rs:20` asks |
| **Master of none** (50): every trained skill counts 5 higher | `talents/master_of_none.toml:4-7` (`trained_skills` 5) | `Actor::skill_bonus` (`world/turn/actor.rs:615-620`) |

`git grep '"bard"' crates/*/src` finds no rule, only tests and UI cases.

## 2. The change

### 2.1 Four pickable talents

| Talent | `tree` | `needs` | The table grants it at |
|---|---|---|---|
| Travelled hands | `weaponcraft` | `level = 6` | 6 |
| Jack of all trades | `scholar` (learning, beside Skill focus and Quick learner) | `level = 25` | 25 |
| Master of none | `scholar` | `talents = ["jack_of_all_trades"], level = 50` | 50 |
| Throw your voice | `shadow` (stealth and hearing; its `systems` are `hearing`, `stealth`) | `skills = { bluff = 30 }, level = 32` | 32 |

Each one drops `granted`, and the table keeps its rows. A granted talent skips `needs`
(`class.rs:64-84`), so the bard keeps each one at its level, with no pick spent. Each level gate
equals its table level, as in the siblings and Sic 'em (`talents/sic.toml:9`), so the bard is
granted each one before it could pick it, and `held_already` (`class.rs:90-108`) never fires. The syntax
already exists: `needs = { level = N }` (`talents/conductor.toml:9`), `talents = [..]` with
`level` (`beast_of_burden.toml:7`), and `skills = { x = N }, level = L` (`ambusher.toml:6`,
`sic.toml`).

**Why these gates.**
- **Travelled hands and Jack** are open to anyone at the bard's level. Neither one can be a dead
  pick: no class trains every skill, and no starting character holds every weapon at 10.
- **Master of none** is chained on Jack, so it becomes "a talent that adds a step". Without the
  chain, one pick at 50 would give +5 to every trained skill, against Skill focus's +25 to one
  skill (`skill_focus.toml:7`). The chain costs two picks. It is never dead either, because Jack
  leaves everything trained.
- **Throw your voice** is a lie told with your voice, so it asks for Bluff (#2795's own idea).
  Bluff is not a school, and non-casters have it:
  - the bard trains it at `2d6+10`, the thief and the aristocrat at `2d4+4`
    (`classes/08-thief.toml:10`, `12-aristocrat.toml:6`);
  - the witch (25 %) and the merchant (40 %) may get it as an optional skill
    (`10-witch.toml:11`, `15-merchant.toml:8`), and so may one race (40 %, `races.toml:169`);
  - anyone gets it from Jack of all trades.

  Bluff 30 by level 32 asks a thief or an aristocrat (starting at 6 to 12) to spend some of
  their rolls on Bluff over the run. Its marks come only from feints, one attack in ten
  (`skills/bluff.toml:13`), so the die stays small. For the witch's and merchant's optional
  `2d4`, and for Jack's 2 to 5, it takes more. At creation nobody reaches 30: the bard's best is
  22, plus a race's 6.

### 2.2 Jack of all trades opens no magic (decided, not asked)

Today Jack takes up every skill you lack (`jack.rs:27-36`). A pickable Jack would break two
rules of the owner's:

- **Schools are trained only.** "A casting class starts with its schools … classes only add"
  (`spec/11-magic.md:57`). A pickable Jack would hand all eight schools to a warrior.
- **Non-casters learn no spells.** `docs/design/no-caster-level.md` §3.2 decided this for the
  warrior, thief, berserker, commoner, craftsperson and merchant ("No spell craft skill, no
  learning spells"). Study needs Decipher script trained at all
  (`skills/decipher_script.toml:15-17`, `spec/11-magic.md:54`), and outside creation only Jack
  trains a skill. Jack is the one way through, and it was unchecked only because the bard alone
  had it.

**The change, data only:** `except = ["abjuration", "decipher_script", "divination",
"enchantment", "evocation", "illusion", "necromancy", "restoration", "spellcraft",
"transmutation"]`. The field exists for this, and the loader checks each id
(`content/talent.rs:659-661`).

**What the bard loses, and the one data line that keeps it whole:**
- Decipher script and Spellcraft: nothing. The bard trains both from creation (`02-bard.toml:6`).
- Abjuration, Necromancy and Transmutation: no bard spell is of these schools, so it loses
  three skills at 2 to 5 that it never uses. That is below the +2 the school curve gives at 9
  (`skills/evocation.toml:10-12`).
- **Evocation is a real loss**, and the slice prevents it. The bard's own Thunderclap, granted
  at 25 beside Jack, is an evocation (`spells/thunderclap.toml:8`). Today Jack takes Evocation
  up at that level, and Thunderclap's casts then mark it and grow it. Excepted, it would stay
  untrained, and an untrained skill takes no marks (`spec/12-character.md:108`). Thunderclap
  would then never get a school bonus. **So the bard's `skills` gain `evocation = "2d4"`**,
  beside its other "step lower" schools (`02-bard.toml:6`, `spec/11-magic.md:57`). The bard
  then holds Evocation from creation, rather than from 25 as Jack gives it today.

**The other way** is a rule in `jack.rs` that skips any skill with the `school` benefit. It needs
no list, but it is code, it doesn't cover Decipher script and Spellcraft, and the data way works.

### 2.3 The menu group (the one code line)

`Ability::source` puts Throw your voice under **Class** (`ability.rs:961`). A thief who picks it
would see it under a heading that says it comes from her class. Throw your voice is its own
variant, not a `ClassActive`, so it joins the existing Talent arm (`ability.rs:962`):

```rust
Ability::SecondWind | Ability::BloodMagic | Ability::ThrowVoice => Source::Talent,
```

`Ability::every` sorts by source (`ability.rs:591`), so moving the arm is enough. The class slot
at `:527-528` moves into the talents chain, with its comment. Then the bard has no class active
left, and its menu loses its **Class** heading.

**With the siblings.** #2973, #2979 and #2980 each add a `Ability::Class(..) => Source::Talent`
arm above `Ability::Class(_)`. If the integrator merges those into one Talent arm, this variant
joins it. That arm must stay above `Class(_)`. A bare `Ability::ThrowVoice` may sit in either arm.

## 3. What each player gains

- **Any Bluff liar, from level 32** (a thief, an aristocrat, a merchant): Throw your voice, to
  draw a guard round a corner.
- **Anyone, from level 6:** Travelled hands, a beginner's 10 in every weapon and style.
- **Anyone, from level 25:** Jack of all trades. Every non-school skill they lack is trained
  a little, and with it come that skill's uses: Music's songs, Handle animal's Tame, Steal,
  Pick lock, Heal, a feint on every blow (Bluff), and the crafts' lowest recipes. No school of
  magic, no Decipher script and no Spellcraft, so no spells (§2.2).
- **Anyone with Jack, from level 50:** Master of none.
- **The bard's edge:** it gets all four free and at their gates' levels, with no pick and no
  Bluff 30 asked. It starts with Bluff, Music and now Evocation trained, and it keeps its own enhancers: Rousing song, Virtuoso,
  Practised feint, and its five free spells (§1).

## 4. Owner choice

**Q1. Throw your voice: a talent or a Bluff use.**
- **A. A Shadow talent gated by Bluff 30 at level 32 (recommended).** Data, plus the one menu
  arm.
- B. Bluff's use, as Tame is Handle animal's (#2795's idea): everyone trained in Bluff has it, at
  some value. The machinery:
  - a new skill effect (`skills::Effect::ThrowVoice`), with its kind and a benefit on
    `skills/bluff.toml`;
  - `had_by` reading it (`ability.rs:735`), as songs read `song_degrees`;
  - a `use_of` arm (`ability.rs:606`), and the source moved to `Source::Skill`;
  - the talent, its `StealthEffect::ThrowVoice` (`talent/stealth.rs:45,140`), its `fi` lines
    and the table row deleted, with the wiki line that names it
    (`xtask/src/wiki/talents/stealth.rs:61`).

  The bard would then lose the row and keep only its high Bluff. A is smaller, and it keeps a
  step for the bard.

**Decided, not asked:**
- Travelled hands, Jack of all trades and Master of none become pickable. #2795 lists them as
  exclusive, and the bard keeps its song and feint enhancers.
- Jack excepts the schools, Decipher script and Spellcraft, and the bard trains Evocation (§2.2).

## 5. Build slice (one PR, under Q1 A)

**Data:** `talents/{travelled_hands,jack_of_all_trades,master_of_none,throw_voice}.toml` (`tree`,
`granted`, `needs`, and Jack's `except`); `classes/02-bard.toml:6` gains `evocation = "2d4"`
(§2.2). Comments: `classes/02-bard.toml:24-32` (the four are
pickable too), `talents/jack_of_all_trades.toml:1`.

**Code:** the arm and the slot (§2.3). The test line `ability.rs:1578` asserts that the first Class
entry is an `Ability::Class(_)`, so it no longer names one. Comments:
- `ability.rs:41-43` ("the bard's (design §4.8, at level 16)");
- `ability.rs:201-202` (`Source::Class`: "and throwing one's voice");
- `ability.rs:687` ("(the bard's)");
- `talent/stealth.rs:44` ("the bard's");
- `world/turn/voice.rs:17-18` ("the bard's Throw your voice");
- `content/stat_training.rs:157` (Throw your voice called "a class active");
- `world/classes/jack.rs:1-3` ("Sneak attack, the thief's": no such skill now; say the schools
  and the two spell-learning skills);
- `talent/growth.rs:54,87` and `world/turn/actor.rs:614` call `trained_skills` "Jack of all
  trades". It is Master of none.

Data comment: `rules/tuning.toml:22` ("Throwing one's voice (the bard's)").

**Red tests first.** Core, one behaviour each, no number restated from data. They use
`talent::may_take` on a built `Candidate`, as `world/allies/handle_animal_tests.rs:112-125` does:
- `throw_voice_is_offered_at_its_bluff` (red: `Refusal::Granted`) and
  `throw_voice_is_not_offered_below_its_bluff`, which asserts `Err(Refusal::Unmet(_))` (red too:
  `Granted` today);
- the same pair for Travelled hands and Jack of all trades (the level);
- `master_of_none_is_not_offered_without_jack` (`Unmet`; red: `Granted`);
- the edited `class_rogue_tests.rs:643` (below) is the red test for the `except`: it already
  loops over every skill of a bard from 24 to 25, and its new arm (a school, Decipher script or
  Spellcraft the bard lacked stays untrained) is red today, when Abjuration is taken up. It is a
  rule over the content, so a school added later without its `except` fails it. No new test
  duplicates it;
- `throw_voice_is_listed_as_a_talent` (`Ability::source`; red: `Source::Class`).

Taking up skills, raising weapon values, the +5 and the voice need no new test. They read the
talent (§1), and the pick path calls the same hand-outs (`talent.rs:375-376`).

**Tests that move:** each of these changes because its premise changes, and the PR says so.
In `world/classes/class_rogue_tests.rs`:
- `:643` (`jack_of_all_trades_takes_up_every_skill_but_sneak_attack_…`):
  - its "every other is taken up" arm skips the excepted skills (the red arm above);
  - its `sneak_attack` arm is dead already (there is no such skill in `skills/`), so it goes,
    and the test is renamed;
  - its comment at `:660-661` changes: `levelup:auto` rolls on the first trained skill in file
    order, Abjuration today, Alchemy after.
- `:719` (`throw_your_voice_is_the_bards_alone`): a warrior without the talent is still
  refused, and the bard still has it at 32. Rename it.

`:173` and `:669` do not move. The `(class)` label comes from the class's table, not the tree
(`perception/truth.rs:1367-1371,1417`), as Fast healer's already does.

**Snapshots** (read each diff):
- `crates/ascmearc/src/ui/snapshots/…abilities-menu-bard.snap`: Throw your voice moves from Class
  to a Talents group after Spells, and the Class heading goes. Skills keep their letters (`i`
  on), so `…abilities-menu-bard-songs.snap` (page 2) is not expected to move.
- `levelup:auto` takes the first offer tree by tree in file order
  (`world/character/talent.rs:392-420`), so a scripted non-bard could now auto-pick one of the
  four. Read every snapshot or test that moves, not only the ones named here.
- **The levels stream shifts for every bard past 25.** Jack rolls each skill it takes up from
  `levels_rng` (`jack.rs:32-34`). Four fewer are taken up: Abjuration, Necromancy and
  Transmutation are excepted, and Evocation is trained from creation. So every later draw on that
  stream moves. So does the first skill `levelup:auto` rolls on. A test or snapshot that shows a
  bard past 25 with exact values may move for this reason alone. That is the expected cause, and
  the PR says so. `abilities-menu-bard.snap` shows no values.
- No chargen snapshot moves: every gate has a level of 6 or more.
- Generated wiki tables: `talents-fighting.md`, `talents-exploring.md` and `talents-mind.md` (the
  four rows), `class-levels.md` (the bard's four rows link out, `xtask/src/wiki/talents.rs:395-404`),
  and the abilities table's holders. `xtask/src/wiki/abilities.rs:99-101` reads class tables only.
  Write it as Second wind's line (`:92`): "everyone with the Throw your voice talent".

**Language:** no line changes. All four descriptions read for anyone, in en and fi
(`assets/lang/fi/data/talent.toml:615-619,718,1207,1243-1247`). Run `cargo xtask lang --check
--strict fi`.

**Spec:** no line changes. `spec/` names none of the four.

**Docs** (from `git grep -n -i -E "throw(ing)? (your|one's) voice|throw_voice|jack of all
trades|master of none|travelled hands"`):
- `docs/dev/screens.md:469` (`Ability::ThrowVoice`, now Talent);
- `docs/dev/progression.md:491` (Master of none: a Scholar pick after Jack; it already
  wrongly says "granted at 25") and `:540-542` (what `class_rogue_tests.rs` covers);
- `docs/dev/progression.md:243` ("Travelled hands, the bard's"; the row also names `weapon_ranks`
  and `raise_ranks`, which are now `weapon_values` and `raise_values`) and `:244`
  (`take_up_skills`: the bard's `except` holds the schools, Decipher script and Spellcraft).

**Wiki** (`cargo xtask wiki`, then `--check-links`):
- `class-bard.md:12,40-50`: anyone may pick the three; the bard gets them free. Drop "except
  Sneak attack, the thief's", and say Jack never takes up a school of magic, Decipher script or
  Spellcraft. The bard's class card (generated) shows Evocation.
- `abilities.md:51-55`: "Bards learn it at level 16" is wrong already. Say: a Shadow talent, for
  anyone with Bluff, and the bard's at 32.
- `hearing.md:198`: who can throw their voice (the talent).
- `skill-benefits.md:114`: the `class-bard.md#talent-master-of-none` anchor moves to
  `talents-mind.md`.
- `TERMS.md:245`: Travelled hands and Jack of all trades now point to their talents pages.

**Saves:** pinned per version, so no shim. A saved bard keeps its talents by id.

## 6. Overlaps

- **The menu arm:** `ability.rs:944-962` is shared with #2973, #2979 and #2980 (§2.3).
  Throw your voice has its own variant, so its edit is one word in the existing Talent arm.
- **`wiki/src/abilities.md`:** #2973, #2974, #2979 and #2980 edit its class-abilities list
  (`:73-75`). This design edits only the Throw your voice line (`:51-55`).
- **`class_rogue_tests.rs`:** the Ranger (#2800) edits only `:338-340`, and this design edits
  `:643-679` and `:719-728`, so the hunks are separate.
- **`docs/dev/progression.md`:** each slice rebases its sentence.
- **The Warrior (#2974)** keeps Armour drill, the other `weapon_values` talent. This design
  doesn't touch it.
