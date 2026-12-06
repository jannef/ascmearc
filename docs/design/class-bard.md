# The Bard, thinner on shared systems (#2795)

Part of #2791. Merges round 1 (this file's first version) and round 2 (PR #2984's comment), on
`origin/main` at 33418b3af. Paths under `assets/data/` and `crates/ascmearc-core/src/`. Not built.

**Summary.** The bard holds no big system to pull out, as rage or martial arts were. Its shared
parts are shared already: the songs are Music's uses (`rules/songs.toml`, #2792), the feint is
Bluff's rider (`skills/bluff.toml:13-15`), and its spells have grimoires. **One class-only
mechanic is left: Throw your voice.** It becomes **Bluff's use**, the way Intimidate is
Intimidate's (`ability.rs:734`). Everyone trained in Bluff can throw their voice: the thief, the
aristocrat, and by chance the merchant and the witch. **Travelled hands is folded into Jack of
all trades**, which stays the bard's: one "a little of everything" talent at 25. Rousing song,
Virtuoso and Practised feint stay as the bard's enhancers, and Master of none stays its capstone.
**The magic changes (owner, 2026-12-06, §4):** no Mend, no healer. The bard starts with **one spell
by race**, as the wizard does (the `races` rows of #3113), trained in that spell's school alone:
storytellers in Illusion, charmers and warrior poets in Enchantment. One new small Illusion spell,
**Phantasm**, since Illusion has none a level-1 caster can cast. No later spell rows.

**New common system: none,** so no clean-slate design issue. Throw your voice joins the existing
"a skill's use" pattern (Heal, Tame, Intimidate, Pick lock: `ability.rs:600-615`).
**Machinery:** added, one skill effect (`throw_voice`, a gate) and one mark (`Use::ThrowVoice`).
Removed, the `throw_voice` talent effect, its talent, the `Source::Class` arm, the class slot in
`Ability::every`, the `travelled_hands` talent, and the spell talents only the bard held
(Thunderclap, Bind, Sense the quick). Added in data, one spell and its talent (Phantasm). The
bard's table drops from 13 rows to 7 levels.

## 1. What the bard has today (`classes/02-bard.toml:33-47`)

| Row (level) | Today | Verdict |
|---|---|---|
| Mend 1, Mesmerise 16, Thunderclap 25, Bind 32, Sense the quick 40 | spell rows; each spell has a grimoire | **go** (§4): one spell by race at 1 instead. The spells stay in the world (grimoires, scrolls, creatures) |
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
- **Round 1's ten-id `except` list is not wanted.** Decipher script and Spellcraft are the
  bard's from creation (`02-bard.toml:6`), so Jack never takes them up, and the list named
  `restoration`, gone under #3018. Jack's `except` is the schools alone (next point).
- **Jack takes up no school** (owner, 2026-12-06: "we want 3.5 bard"). The bard is trained in
  one school, its spell's (§4); Jack would hand it the other seven at 1d4+1, a wizard's breadth a
  3.5 bard never had. So Jack gains `except = ["abjuration", "conjuration", "divination",
  "enchantment", "evocation", "illusion", "necromancy", "transmutation"]`: the eight, since the
  bard's own school varies by race and is trained already. A bard who wants another school
  learns its spells from grimoires without the bonus, as anyone may (`spec/11-magic.md`).
  The levels stream of a bard past 25 moves (fewer rolls): expected, read the diffs.

## 4. Magic: a starting spell by race, one school, no healer

The owner (2026-12-06): *"bards get illusion and that's it. take their starting spell away and
give some illusion spell insteade. we want 3.5 bard, not 5e healer bard"*; then *"perhaps select
the starting spell and skill per race, same as wizards. some are story tellers, some are
charmers, some are warrior poets etc"*, and *"no, do not defer it. just fold it in to this same
thing"*.

- **Mechanism: the wizard's, reused** (`docs/design/class-wizard.md` §4.1, built by #3113). A
  level-1 row with `races` gives its spell talent only to those races, and trains the spell's
  school at the class's Spellcraft dice (the bard's `2d4+4`). Nothing new.
- **One school.** `skills` drops `enchantment`, `divination`, `illusion` and `conjuration`. The
  raced row trains the one school; there is no Evocation beside it (that is the wizard's).
- **No Mend for anyone.** The bard's Mend row goes; Mend stays the priest's and a grimoire's.
- **No later spell rows.** Mesmerise at 16, Thunderclap 25, Bind 32 and Sense the quick 40 go.
  The bard learns further spells from grimoires and its kit's random scrolls (unchanged). The
  talents Thunderclap, Bind and Sense the quick are granted by nothing after this and are
  deleted; their spells stay (creatures cast Bind and Mesmerise, grimoires teach all four).

### 4.1 The starting spell by race

**Owner-approved defaults, to tune later** (the owner, 2026-12-06: "just auto-approve the list
for me, we can fix it later"). Every race may be a bard (`02-bard.toml` has no `races_not`), so
each is named by exactly one row (#3113's load check).

| Archetype | Spell (difficulty) | School | Races |
|---|---|---|---|
| Storytellers | **Phantasm** (10, new, §4.2) | Illusion | human, gnome, halfling, kobold, lizardfolk |
| Charmers | Mesmerise (13) | Enchantment | elf, half-elf, drow |
| Charmers, low sort | Evil eye (8) | Enchantment | goblin, ratfolk |
| Warrior poets | Blessing (11), a war chant | Enchantment | dwarf, duergar, half-orc |

- Mesmerise is one above the wizard's 8 to 12 band. It is the charmer's spell and was the
  bard's; a level-1 bard's check (2d12 + Spellcraft + a school at 2d4+4) makes it more often
  than not.
- Blessing is words only, a chant before the fight: the warrior poet's buff. Evocation was not
  needed.
- In data: four rows, `{ level = 1, talent = "phantasm", races = [...] }`, `"mesmerise"`,
  `"evil_eye"`, `"blessing"` (each talent exists but Phantasm's).

### 4.2 Phantasm, a new Illusion spell

Illusion has two spells, Glamour (16) and Silence (19), none a level-1 caster can cast, and the
storytellers need one. Phantasm is the 3.5 bard's silent image made a weapon: a figment only its
target sees. It is built from existing kinds only, a `hex` ray with Fear's fleeing status (as
`fear.toml` and `rebuke.toml` lay it), so the fear rule's Willpower check and its "the mindless
pay it no heed" hold unchanged. A gesture only: it is cast while Silenced, when the songs are not.

```toml
# Phantasm (the bard design §4.2): a figment only its target sees, the storytellers' first
# spell. Illusion: Fear's fleeing, one foe, a gesture only.
[[spell]]
id = "phantasm"
name = "Phantasm"
description = "A shape only one foe you see nearby can see looms over it: it runs from you a moment, and fights only when cornered."
difficulty = 10
school = "illusion"
kind = "hex"
shape = "ray"
resolution = "auto"
components = ["somatic"]
range = 6
effect = { status = "frightened", severity = 1, difficulty = 13 }

[spell.grows]
range = "willpower 14 7, 18 8"
degrees = "presence 14 2, 18 3"

[spell.ranks]
2 = { cells = 1 }
3 = { mana_off = 10 }
4 = { degrees = 1 }
5 = { time_off = 20 }
6 = { cells = 1 }
7 = { mana_off = 10 }
8 = { time_off = 20 }
9 = { cells = 1 }
10 = { mana_off = 10, time_off = 10 }
```

Its fear difficulty is 13 where Fear's burst is 17: one foe, one degree, a level-1 spell. Its
talent is `talents/phantasm.toml`, `tree = "class"`, `granted = true`, `{ kind = "spell", spell =
"phantasm" }`, as `mesmerise.toml`. Its scroll and grimoire come as every spell's do. Finnish name
suggested: *Harhakuva*.

## 5. The bard after

Starting skills lose the four schools (§4); kit and `creation_talents = 1` are unchanged.

| Level | Row |
|---|---|
| 1 | the race's spell (§4.1) and its school; from creation Bluff and Music 2d6+10: Inspire, the feint, **Throw your voice** |
| 6 | Practised feint |
| 12 | Fast healer |
| 18 | Rousing song |
| 25 | Jack of all trades (skills but the schools, and weapons) |
| 50 | Master of none |
| 60 | Virtuoso |

## 6. Systems looked at and not proposed

| Candidate | Why not |
|---|---|
| Performance (busking, crowds, coin) | new machinery no one asked for; Music's songs already made it common |
| Taking up skills for everyone | the owner removed Apprentice (§3) |
| The lute adds to songs | a new object field; the songs scale with Music |
| Later spell rows (Glamour, Silence) | the school varies by race now, and the owner likes thin classes; grimoires teach them |

## 7. Slices (test-first, one PR each)

| # | Slice | Depends on |
|---|---|---|
| 1 | Throw your voice on Bluff | none |
| 2 | Jack takes in Travelled hands, and no school | none |
| 3 | Phantasm, a new Illusion spell | none |
| 4 | The bard's starting spell by race | #3113, slice 3 |

1. **Throw your voice on Bluff.** Red: a thief trained in Bluff, without the talent, has
   `Ability::ThrowVoice` (red: refused); one untrained in Bluff does not; its source is
   `Source::Skill` (red: `Class`). Then: the effect, the mark and its call in `voice.rs`, the
   `use_of` arm, Bluff's data; delete `talents/throw_voice.toml`, `StealthEffect::ThrowVoice`
   (`talent/stealth.rs:45,140`), the class slot (`ability.rs:527-528`) and its test line
   (`:1577`), the talent's en and fi lines, the README line, the table row. Moves:
   `class_rogue_tests.rs:719` (`throw_your_voice_is_the_bards_alone`: its premise goes), the
   `abilities-menu-bard*` snapshots (the Class heading goes). Stale lines: `rules/tuning.toml:22`,
   `talent/stealth.rs:44`, `ability.rs:687`, `world/turn/voice.rs:17-18`,
   `content/stat_training.rs:157`. Docs: `docs/dev/progression.md:59,221`,
   `docs/dev/screens.md:469`, `docs/dev/hearing.md:54`; wiki `abilities.md:52`
   (and its stale "level 16"), `hearing.md:198`, Bluff in `skills.md`.
2. **Jack takes in Travelled hands, and no school.** Red: Jack raises an unused weapon skill to 10
   (red: stays untrained); `class_rogue_tests.rs:643`'s school arm edited so a school the bard
   lacked stays untrained past 25 (red: 1d4+1). Jack gains `weapon_values to 10` and the
   eight-school `except` (§3). Delete `travelled_hands.toml`; Practised feint to 6; the table's
   comment (`02-bard.toml:24-32`). The levels stream of a bard past 25 moves: read every
   snapshot's diff. Docs: `docs/dev/weapon-skills.md:35`, `docs/dev/progression.md:243` (also
   stale: `weapon_ranks`, `raise_ranks`); wiki `class-bard.md:12,40`, `TERMS.md`.
   **Stale "Sneak attack" lines, fixed here:** `world/classes/jack.rs:1-3`,
   `wiki/src/class-bard.md:46`, `class_rogue_tests.rs:643` (its name) and `:657` (a dead
   `sneak_attack` arm). Also `talent/growth.rs:54,87` and `world/turn/actor.rs:614` call
   `trained_skills` "Jack of all trades": it is Master of none.
3. **Phantasm.** Content (§4.2): the spell, its talent, en and fi lines (name, description, the
   talent's). Red only if the loader refuses a fleeing status on a ray: then the red test is that
   `phantasm` loads. Otherwise one behaviour test: a minded foe that fails the fear check runs
   from the caster (the fear rule on a ray, which no spell had). Wiki: the spell tables
   (generated), `magic.md`'s Illusion line.
4. **The bard's starting spell by race.** After #3113 (the `races` rows) and slice 3. The four
   raced rows of §4.1; `skills` drops the four schools; the Mend, Mesmerise (16), Thunderclap,
   Bind and Sense the quick rows go; delete the talents `thunderclap`, `bind`, `sense_the_quick`
   and their en and fi lines. Red: `a_bard_starts_trained_in_its_spells_school_alone`, over every
   race, reading the spell from the content (red: four schools today). #3113's tests cover the
   rows themselves; no test restates the table. May move: bard scenarios (`showcase`), the
   `abilities-menu-bard*` and creation snapshots, tests that cast a bard's Mend. Docs:
   `spec/11-magic.md` (the bard's one school), `docs/dev/spells.md`; wiki `class-bard.md` with
   the race table.

All: Finnish for every new or changed player line (`cargo xtask lang --check --strict fi`); the
wiki in the same PR (`cargo xtask wiki`, `--check-links`). Saves are pinned per version: a saved
bard's deleted talents need no shim.

## 8. Owner decisions

1. **Throw your voice for anyone trained in Bluff**, the bard from level 1: yes (2026-12-06).
2. **Travelled hands folded into Jack of all trades at 25**: yes (2026-12-06).
3. **The bard's magic** (2026-12-06): no healer; one starting spell by race in one school; the
   race table approved as drafted, to tune later (§4).
