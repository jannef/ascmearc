# The Bard, thinner on shared systems (#2795)

Part of #2791. Merges round 1 (this file's first version) and round 2 (PR #2984's comment), on
`origin/main` at 33418b3af. Paths under `assets/data/` and `crates/ascmearc-core/src/`. Not built.

**Summary.** The bard holds no big system to pull out, as rage or martial arts were. Its shared
parts are shared already: the songs are Music's uses (`rules/songs.toml`, #2792), the feint is
Bluff's rider (`skills/bluff.toml:13-15`), and its five spells have grimoires. **One class-only
mechanic is left: Throw your voice.** It becomes **Bluff's use**, the way Intimidate is
Intimidate's (`ability.rs:734`). Everyone trained in Bluff can throw their voice: the thief, the
aristocrat, and by chance the merchant and the witch. **Travelled hands is folded into Jack of
all trades**, which stays the bard's: one "a little of everything" talent at 25. Rousing song,
Virtuoso and Practised feint stay as the bard's enhancers, and Master of none stays its capstone.

**New common system: none,** so no clean-slate design issue. Throw your voice joins the existing
"a skill's use" pattern (Heal, Tame, Intimidate, Pick lock: `ability.rs:600-615`).
**Machinery:** added, one skill effect (`throw_voice`, a gate) and one mark (`Use::ThrowVoice`).
Removed, the `throw_voice` talent effect, its talent, the `Source::Class` arm, the class slot in
`Ability::every`, and the `travelled_hands` talent. The bard's table drops from 13 rows to 11.

## 1. What the bard has today (`classes/02-bard.toml:33-47`)

| Row (level) | Today | Verdict |
|---|---|---|
| Mend 1, Mesmerise 16, Thunderclap 25, Bind 32, Sense the quick 40 | spell rows; each spell has a grimoire | shared already. Stay |
| Fast healer 12 | the Vigour pick, named by the table (#790) | shared. Stays |
| Practised feint 12 | feint +4, the thief's too (`08-thief.toml:36`) | an enhancer. Moves to **6** to fill Travelled hands' row |
| Rousing song 18, Virtuoso 60 | cheaper and stronger songs | enhancers of Music. Stay |
| Travelled hands 6 | `weapon_values to 10` (`talents/travelled_hands.toml:9`) | **folded into Jack** (§3) |
| Jack of all trades 25, Master of none 50 | `take_up_skills 1d4+1`, `trained_skills +5` | the bard's breadth. Stay the bard's |
| Throw your voice 32 | a talent effect (`ability.rs:735`), `Source::Class` (`:961`) | **becomes Bluff's use** (§2) |

## 2. Throw your voice becomes Bluff's use

| | Now | After |
|---|---|---|
| Who | the bard, from 32 | anyone trained in Bluff: bard (2d6+10), thief and aristocrat (2d4+4, `08-thief.toml:10`, `12-aristocrat.toml:6`), merchant 40 %, witch 25 % (`15-merchant.toml:8`, `10-witch.toml:11`) |
| Gate | `talent_mods(..).stealth.throw_voice` | `skills.trains_effect(Effect::ThrowVoice)`, as Intimidate (`ability.rs:734`) |
| Menu | `Source::Class` | `Source::Skill`, in Bluff's place (`use_of`, `ability.rs:606`) |
| `skills/bluff.toml` | `kind = "rules"` | `kind = "action"` (as `intimidate.toml:5`); benefit `{ effect = "throw_voice" }` (a gate; a flat curve if the loader asks one); mark `{ on = "throw_voice", chance = 10 }`, Bluff's feint chance, so a spammed lure grows it slowly |
| Unchanged | range (`rules/tuning.toml`), cost, Silenced blocks it, the noise path (`world/turn/voice.rs`) | |

Round 1 kept it a talent and made it pickable (Shadow, Bluff 30, level 32). That is the
"pickable talents with gates" shape the owner rejected on #2973 ("almost worthless"). A lure that
costs a turn and only moves creatures toward a sound (`voice.rs:1-7`) is safe from level 1.

## 3. Jack of all trades stays the bard's, and takes in Travelled hands

- `jack_of_all_trades.toml` gains `weapon_values to 10` beside `take_up_skills` (both kinds exist).
  `travelled_hands.toml` goes. Weapon skills now appear at 1 on first use, so the lift at 6 was a
  small one that went to the bard alone.
- **Not opened to all.** The owner removed the general form once: *"get rid of apprentice talent
  … replace with skill focus that gives effective +10 or something"* (owner, #955, quoted in
  `docs/design/talent-ranks.md:15`). Round 1's pickable Jack also broke "No spell craft skill, no
  learning spells. That is fine." (owner, `docs/design/no-caster-level.md:272`) unless patched.
- **So round 1's `except` list is moot.** Decipher script and Spellcraft are the bard's from
  creation (`02-bard.toml:6`), so Jack never takes them up; the non-caster rule only bit through a
  pickable Jack. The list also named `restoration`, which the loader would refuse once #3018
  lands. No `except`.
- **The schools still matter to the bard's take-up, and that is wanted.** The bard holds
  Enchantment, Divination, Illusion and Restoration (Conjuration after #3018). Jack takes up the
  other four (Abjuration, Evocation, Necromancy, Transmutation) at 1d4+1. That keeps to
  `spec/11-magic.md:57`: a school only adds to its own spells' checks, "classes only add". It
  gives Evocation at 25, the level Thunderclap (`spells/thunderclap.toml:8`, evocation) arrives,
  so its casts mark it from the first. **Round 1's `evocation = "2d4"` line is not needed**, and
  the levels stream of a bard past 25 does not move.

## 4. The bard after

Starting skills, kit and `creation_talents = 1` are unchanged.

| Level | Row |
|---|---|
| 1 | Mend; from creation Bluff and Music 2d6+10: Inspire, the feint, **Throw your voice** |
| 6 | Practised feint |
| 12 | Fast healer |
| 16 / 25 / 32 / 40 | Mesmerise / Thunderclap / Bind / Sense the quick |
| 18 | Rousing song |
| 25 | Jack of all trades (skills and weapons) |
| 50 / 60 | Master of none / Virtuoso |

## 5. Systems looked at and not proposed

| Candidate | Why not |
|---|---|
| Performance (busking, crowds, coin) | new machinery no one asked for; Music's songs already made it common |
| Taking up skills for everyone | the owner removed Apprentice (§3) |
| The lute adds to songs | a new object field; the songs scale with Music |

## 6. Slices (test-first, one PR each)

1. **Throw your voice on Bluff.** Red: a thief trained in Bluff, without the talent, has
   `Ability::ThrowVoice` (red: refused); one untrained in Bluff does not; its source is
   `Source::Skill` (red: `Class`). Then: the effect, the mark and its call in `voice.rs`, the
   `use_of` arm, Bluff's data; delete `talents/throw_voice.toml`, `StealthEffect::ThrowVoice`
   (`talent/stealth.rs:45,140`), the class slot (`ability.rs:527-528`) and its test line
   (`:1577`), the talent's en and fi lines, the README line, the table row. Moves:
   `class_rogue_tests.rs:719` (`throw_your_voice_is_the_bards_alone`: its premise goes), the
   `abilities-menu-bard*` snapshots (the Class heading goes). Docs: `docs/dev/progression.md:59,221`,
   `docs/dev/screens.md:469`, `docs/dev/hearing.md:54`; wiki `abilities.md:52`
   (and its stale "level 16"), `hearing.md:198`, Bluff in `skills.md`.
2. **Jack takes in Travelled hands.** Red: Jack raises an unused weapon skill to 10 (red: stays
   untrained). Delete `travelled_hands.toml`; Practised feint to 6; the table's comment
   (`02-bard.toml:24-32`). Docs: `docs/dev/weapon-skills.md:35`, `docs/dev/progression.md:243`
   (also stale: `weapon_ranks`, `raise_ranks`); wiki `class-bard.md:12,40`, `TERMS.md`.
   **Stale "Sneak attack" lines, fixed here:** `world/classes/jack.rs:1-3` ("those the effect
   excepts (Sneak attack, the thief's)": no such skill, and Jack excepts nothing);
   `wiki/src/class-bard.md:46` ("except Sneak attack, the thief's");
   `class_rogue_tests.rs:643` (its name) and `:657` (a dead `sneak_attack` arm), renamed and
   trimmed with the premise said in the PR. Also `talent/growth.rs:54,87` and
   `world/turn/actor.rs:614` call `trained_skills` "Jack of all trades": it is Master of none.

Both: `cargo xtask wiki`, `--check-links`, `cargo xtask lang --check --strict fi`. Saves are
pinned per version: a saved bard's two deleted talents need no shim.

## 7. Owner questions

1. **Throw your voice for anyone trained in Bluff**, the bard from level 1 not 32? *Recommend yes:*
   a lure that costs a turn, and the thief gains a tool that suits it.
2. **Fold Travelled hands into Jack of all trades at 25, or delete it outright?** *Recommend fold:*
   no machinery either way, and the bard keeps "every weapon a little".
