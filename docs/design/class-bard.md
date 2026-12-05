# The Bard enhances shared systems (#2795)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974), Ascetic (#2977), Witch (#2979) and Wizard (#2980) designs use:
a class thing that is already a talent, read by the talent and not by the class, becomes a
pickable talent in data, and the class table still grants it early. Written against `origin/main`
at 83fd07586, after the songs moved to the Music skill (#2792, merged as #2837). Nothing here is
built. Paths are under `assets/data/` and `crates/ascmearc-core/src/` unless given in full.

**Machinery added: one menu arm** (Throw your voice joins the Talent group, `ability.rs:961`), and
one test line that names that group's first entry (`ability.rs:1578`). Everything else is four
talent files' `tree`, `granted` and `needs`, Jack of all trades' `except`, and the docs, wiki and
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
| Throw your voice | `shadow` (stealth and hearing; its `systems` are `hearing`, `stealth`) | `skills = { bluff = 30 }, level = 12` | 32 |

Each one drops `granted`, and the table keeps its rows. A granted talent skips `needs`
(`class.rs:64-84`), so the bard keeps each one at its level, with no pick spent. The syntax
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

  Value 30 at level 12 is a Bluff-trained character who spends a few rolls on it. At creation
  nobody reaches 30: the bard's best is 22, plus a race's 6. A bard that picks it before 32 gets
  the pick back at 32 (`held_already`, `class.rs:90-108`, #790), as the warrior design's Whirling
  charge does.

### 2.2 Jack of all trades never takes up a school (decided, not asked)

Today Jack takes up every skill you lack (`jack.rs:27-36`), the schools included. For the bard
those are Abjuration, Evocation, Necromancy and Transmutation (it trains the other four,
`02-bard.toml:6`). The rule is that each school is "trained only … a casting class starts with its
schools … classes only add" (`spec/11-magic.md:57`). So a pickable Jack would hand eight schools
to a warrior.

- **The change, data only:** `except = ["abjuration", "divination", "enchantment", "evocation",
  "illusion", "necromancy", "restoration", "transmutation"]`. The field exists for this, and the
  loader checks each id (`content/talent.rs:659-661`). A slice test (§5) fails if a school is
  ever added without being excepted.
- **What the bard loses:** four schools it never trained, each at 2 to 5. That is less than the
  +2 the school curve gives at 9 (`skills/evocation.toml:10-12`).
- **The other way** is a one-line rule in `jack.rs` that skips any skill with the `school`
  benefit. It needs no list, but it is code, and the data way works.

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

- **Any Bluff liar, from level 12** (a thief, an aristocrat, a merchant): Throw your voice, to
  draw a guard round a corner.
- **Anyone, from level 6:** Travelled hands, a beginner's 10 in every weapon and style.
- **Anyone, from level 25:** Jack of all trades. Every non-school skill they lack is trained
  a little, and with it come that skill's uses: Music's songs, Handle animal's Tame, Steal,
  Pick lock, Heal, and the crafts.
- **Anyone with Jack, from level 50:** Master of none.
- **The bard's edge:** it gets all four free and sooner (Throw your voice needs no Bluff 30), it
  starts with Bluff and Music high, and it keeps its own enhancers: Rousing song, Virtuoso,
  Practised feint, and its five free spells (§1).

## 4. Owner choice

**Q1. Throw your voice: a talent or a Bluff use.**
- **A. A Shadow talent gated by Bluff 30 at level 12 (recommended).** Data, plus the one menu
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
- Jack excepts the schools (§2.2).

## 5. Build slice (one PR, under Q1 A)

**Data:** `talents/{travelled_hands,jack_of_all_trades,master_of_none,throw_voice}.toml` (`tree`,
`granted`, `needs`, and Jack's `except`). Comments: `classes/02-bard.toml:24-32` (the four are
pickable too), `talents/jack_of_all_trades.toml:1`.

**Code:** the arm and the slot (§2.3). The test line `ability.rs:1578` asserts that the first Class
entry is an `Ability::Class(_)`, so it no longer names one. Comments:
- `ability.rs:41-43` ("the bard's (design §4.8, at level 16)");
- `ability.rs:201-202` (`Source::Class`: "and throwing one's voice");
- `world/classes/jack.rs:1-3` ("Sneak attack, the thief's": no such skill now; say the schools).

Worth a look while there: `talent/growth.rs:54` and `world/turn/actor.rs:614` call
`trained_skills` "Jack of all trades". It is Master of none.

**Red tests first.** Core, one behaviour each, no number restated from data. They use
`talent::may_take` on a built `Candidate`, as `world/allies/handle_animal_tests.rs:112-125` does:
- `throw_voice_is_offered_at_its_bluff` (red: `Refusal::Granted`) and
  `throw_voice_is_not_offered_below_its_bluff`, which asserts `Err(Refusal::Unmet(_))` (red too:
  `Granted` today);
- the same pair for Travelled hands and Jack of all trades (the level);
- `master_of_none_is_not_offered_without_jack` (`Unmet`; red: `Granted`);
- `jack_of_all_trades_takes_up_no_school`: no skill with the `school` benefit that the bard lacked
  at 24 is trained at 25. This is a rule over the content, so a new school without its `except`
  fails it (red: Abjuration is taken up today);
- `throw_voice_is_listed_as_a_talent` (`Ability::source`; red: `Source::Class`).

Taking up skills, raising weapon values, the +5 and the voice need no new test. They read the
talent (§1), and the pick path calls the same hand-outs (`talent.rs:375-376`).

**Tests that move:** each of these changes because its premise changes, and the PR says so.
- In `world/classes/class_rogue_tests.rs`:
  - `:173` (`class_rows` lists "Travelled hands" as a class row; it becomes Weaponcraft's);
  - `:643` (`jack_of_all_trades_takes_up_every_skill_but_sneak_attack_…`): its "every other is
    taken up" arm now skips the schools, and its "(class)" row becomes Scholar's;
  - `:719` (`throw_your_voice_is_the_bards_alone`): a warrior without the talent is still
    refused, and the bard still has it at 32. Rename it.
- The Ranger design (#2800) may edit `the_three_tables_come_with_the_levels` (`:122`) too.

**Snapshots** (read each diff):
- `crates/ascmearc/src/ui/snapshots/…abilities-menu-bard.snap`: Throw your voice moves from Class
  to a Talents group after Spells, and the Class heading goes. Skills keep their letters (`i`
  on), so `…abilities-menu-bard-songs.snap` (page 2) is not expected to move.
- `levelup:auto` takes the first offer tree by tree in file order
  (`world/character/talent.rs:392-420`), so a scripted non-bard could now auto-pick one of the
  four. Read every snapshot or test that moves, not only the ones named here.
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
- `docs/dev/progression.md:244` (`take_up_skills`: the bard's `except` holds the schools).

**Wiki** (`cargo xtask wiki`, then `--check-links`):
- `class-bard.md:12,40-50`: anyone may pick the three; the bard gets them free. Drop "except
  Sneak attack, the thief's", and say Jack never takes up a school of magic.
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
- **`class_rogue_tests.rs`:** shared with the Ranger (#2800).
- **`docs/dev/progression.md`:** each slice rebases its sentence.
- **The Warrior (#2974)** keeps Armour drill, the other `weapon_values` talent. This design
  doesn't touch it.
