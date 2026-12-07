# Ascmearc — A score per character for the graveyard

**Built; this file is history.** Current behaviour is in spec §6 "Saves, permadeath, the graveyard", `docs/dev/saves.md` "The graveyard", and `docs/dev/graves.md`.

Design document (2026-12-07) for #2679, **approved by the owner** (2026-12-07, on #3231: "looks
good to me."; §6 records the choices taken). Written against `origin/main` at afad83a31. Nothing here is built.

The owner (2026-12-03): "generate a **score per character** and use it to rank the graveyard (and
the departed / winners, #2678, #2665), instead of listing characters by experience."

This file answers the issue's four questions and nothing more: what earns score, where its
numbers live, where it is shown, and what happens to the records already written.

## 1. Summary

A run's score is **five terms, each a milestone or a first**. None of them grows by repeating
anything, so the score needs no anti-farming limit:

| Term | Reads | Why it cannot be farmed |
|---|---|---|
| **Danger reached** | the highest danger of any place the player arrived on, at most `danger_cap`, × `danger` | a capped maximum, not a sum |
| **Uniques slain** | each unique creature type whose death was credited to the player: its `level` × `unique` | a unique dies once a run |
| **Creature types first slain** | each creature type (or family) whose first credited kill paid discovery XP: its `level` × `first_kill` | a set of types, each counted once |
| **Quests done** | each quest done at least once × `quest` | a repeatable quest counts once |
| **The ending** | the ending row's `score`; a death has none | one ending a run |

The score is computed when the run ends, written into the graveyard record beside `xp`, and ranks
the Graveyard screen in place of experience. Records written before it have no score: they are
shown as unknown and ranked after every scored one (§6, choice 1). The winners' statues are placed
by score, the first winner still pinned (§6, choice 2).

## 2. What earns score, and what does not

**Credited kills.** A death is credited to the player when they killed it, when their ally did
(its `master`), or when they saw it under a Credit power (`glory`, `world/character/credit.rs`):
the `credited` branch of `world/combat/fight.rs:1449-1468`. Both kill terms read only credited
kills, the same set discovery XP and kill quests read. An ally's kill counts as the player's, as it
does everywhere else. Offspring and halves (`offspring_share`, `counts`) are left out of the tally.

Every input already exists in the run's state but one:

| Input | Where it is today |
|---|---|
| Uniques credited to the player | `Quests::kills` (`world/people/quest.rs:118`), tallied by `tally_kill` (`:1149`) inside the `credited` branch: a type with `unique = true` (`assets/campaigns/ascmearc/data/creatures/ordgar.toml:15`) and a tally of 1 or more. `Quests::slain` (`:122`) is not used: it holds uniques dead **at any hand**, credited or not |
| Creature types first slain | `Discovered::kills` (`world/character/experience.rs:125`), filled by `earn_kill_at` (`:165`, called at `fight.rs:1462`) under the same condition |
| Quests done | `Quests::records` (`world/people/quest.rs:115`): a `QuestRecord` with `completed >= 1` (`:71`), raised when the quest is handed in (`:1001`). `Failed` counts nothing. The `[errand]` is no quest (`assets/data/endings.toml`), and the ending pays for it |
| The ending | `World::ending()`, the row taken (`content/ending.rs:44`, `EndingDef`) |
| A type's `level` | the creature file's `level` (`ordgar.toml:11`, 10; the last duke 40, `last_duke.toml`) |
| **A family's `level`** | kills and first kills are kept by `Content::family_key` (`content/animated.rs:702`): an animated tier or the mimics under the family's id, not a member's. Such an entry is worth the family's **least** level (`Content::family_levels`, `:712`), so killing a stronger member later adds nothing |
| **Danger reached** | **not stored** (§5, `peak_danger`) |

**Why `peak_danger` is stored.** Most of what the player reached can be read back at the end: every
level but an endless floor stays in `state.levels` (`world/levels/endless.rs:146` is the only
`levels.remove`), and an endless branch's deepest floor is kept (`EndlessFloors::deepest`,
`endless.rs:61`), whose danger, `rule.rising(depth)`, does not read the player's level
(`content/access_world.rs:212-219`). What is lost is a **player-scaled area's** danger at arrival:
read again at the end, it comes out at the player's final level. Hellegeat is the one such area
today (`assets/data/dungeons/hellegeat.toml:34`, `max = 30`). Keeping the highest danger as
`discover_level` (`experience.rs:191`) pays arrival XP is one field and one line, and it reads
exactly the danger that arrival XP already reads: by the place (`World::place_at`, a chunk on a
world-sized level). Computing it at the end instead would walk the visited levels and the endless
branches and still be wrong for Hellegeat. So the field stays.

Danger reached reads **danger, never depth**: the levels without one (the towns, the crypts, the
overworld and its local areas) add nothing. It is **capped** (`danger_cap`, §3; choice 3): an
endless branch's danger rises without end (Grundlēas, `assets/campaigns/ascmearc/data/dungeons/grundleas.toml:24`,
1 more a floor), and uncapped a deep dive would outscore carrying the ring out.

**Deliberately ignored**:

| Left out | Why |
|---|---|
| Experience and level | XP grows with every kill, so it rewards grinding, which is the issue's reason for a score. The record keeps `xp` and `level` |
| Gold and wealth | It is spent in shops and lost at death, so a score of it would reward hoarding. Selling loot is a repeatable gain |
| Kills past the first of a type | repeatable |
| Times a repeatable quest was done | repeatable (`completed` counts each) |
| Time taken (turns, game days) | A bonus for speed pushes rushing, and a bonus for time spent rewards waiting. Neither is a deed |
| Depth | danger measures progress, not depth (the owner) |

## 3. The numbers, in data

The multipliers are a `[score]` table in **`assets/data/experience.toml`**, beside `[discovery]`,
the other table of firsts. The ending's points are an optional `score` on each ending row,
described in the field reference `assets/data/endings.toml`. A row without one gives 0, so the
showcase's rows need no edit.

Proposed numbers, for the build PR to check with `cargo dev-cli` runs:

| Number | Proposed | Where |
|---|---|---|
| `danger`, per point of the highest danger reached | 20 | `[score]` |
| `danger_cap`, the most danger that counts | 60 (choice 3) | `[score]` |
| `unique`, per level of each unique credited to the player | 10 | `[score]` |
| `first_kill`, per level of each creature type first slain | 1 | `[score]` |
| `quest`, per quest done | 50 | `[score]` |
| `the_road_home` (loss) | 100 | `beorggeat.toml` |
| `the_ring_in_exile` (victory, rank 1) | 2000 | `beorggeat.toml` |
| `over_beorggeat` (victory, rank 2) | 3000 | `beorggeat.toml` |

With the cap at 60, the danger term is at most 1200, below either victory's points alone.

For scale: a character who reached danger 20, slew Ordgar (level 10), killed 40 types of average
level 8, and did 3 quests scores 20 × 20 + 10 × 10 + 320 + 3 × 50 = 970. One who carried the ring
out with the duke slain after reaching danger 40 scores at least 800 + 3000 = 3800, and 4200 if
the duke's death was credited to them (`over_beorggeat` asks only that he is slain at any hand,
`beorggeat.toml:39`).

**Shown plainly, stated exactly.** The score is a number about a finished run, so the end screens
and the Graveyard screen show it (the issue: "the game may show it plainly"). It is never shown
while the run is going, so no hidden number of play (a level's danger) leaks during play. The
wiki states the formula exactly, from a generated table (`xtask/src/wiki/`): the `[score]` numbers
and every ending row's `score`.

## 4. Where it is shown

| Place | Today | With the score |
|---|---|---|
| **Graveyard screen** (`ui/graveyard_screen.rs`) | sorted by `xp`, then `level`, then `when` (`:240`; `graveyard::by_experience`, `graveyard.rs:312`); a level and an XP column | sorted by score, then `when`, most recent first; unknown scores after all known ones, among themselves as today (`xp`, `level`, `when`). The XP column (`XP_W`) becomes the score column; an unknown score reads "—" |
| **Death screen** (`ui/death_screen.rs`) | the level reached (`:104`) | one more line: "Score: 970." |
| **End screen** (`ui/ending_screen.rs`) | the level reached (`:111`) | the same line |
| **Statues** (Līctūn's mausoleum; Cēaptūn's square and cellars, `docs/design/winners-statues.md`) | by time: the departed oldest first (`world/fixtures/graves.rs`, `bury` step 4); the winners the first ever pinned, then the newest | the winners by score, the highest first, the first winner still pinned (choice 2; `winners-statues.md` §4). Līctūn's departed unchanged: the ruling is for the winner statues |

The number is never cut into a statue's words: in the world, the game stays vague.

## 5. What changes

**Data**: the `[score]` table (5 numbers); `score` on the three Ascmearc ending rows; the field's
line in `endings.toml`'s reference; the score line and the "—" in `assets/lang/en` and `fi`.

**Code**, counted:

| Change | Size |
|---|---|
| `Progress::peak_danger: u32` (`world/character/experience.rs:33`), saved and hashed, left out while 0; `discover_level` keeps the highest `floor_danger` before it returns on no gain (§2, why) | 1 field, 1 line |
| `[score]` read into the experience rules; `EndingDef::score: u32`, default 0 | 5 numbers, 1 field |
| `PerceptionView::own_score() -> Option<u32>`, in a new `perception/score.rs`: the five terms of §1, once the run has ended (death or ending), `None` while it goes on. The view already holds the content, the progress, the quests and the ending (`perception/view.rs:23-51`), so this is the one function; there is no `World::score`. The end screens read it as they read `own_experience` (`:253`) | 1 function |
| `graveyard::Fallen` and `Departed` (`crates/ascmearc/src/graveyard.rs:43`, `:159`) gain `score: Option<u32>`, written by `of_death` and `of_ending` from `own_score`, absent when unknown. The lenient reader already defaults a missing field (`docs/dev/saves.md` "The graveyard") | 2 fields |
| `graveyard::by_score` replaces `by_experience`; `GraveyardScreen::new` sorts the same way | 1 sort, renamed |
| `world::Departed` (`world/fixtures/graveyard.rs:53`) gains `score: Option<u32>`, given by `GraveyardStore::departed`; `bury` step 4 places the winners but the first by score, the highest first (no score last, ties the oldest first; `winners-statues.md` §4, §5) | 1 field, 1 sort |

No new system, file, or store. The graveyard file stays the one deliberate exception to version
pinning: `score` is a new field, never renamed or re-meant. Līctūn's mausoleum is untouched.

**Determinism**: the score is a pure function of the run's state, and `peak_danger` is set by the
same arrival that pays arrival XP, so replays verify.

**Tests**, written before the code, one behaviour each (`perception/score_tests.rs`, reaching the
state with dev actions, reading `world.perception().own_score()`):

- a fresh character, dead at once, scores 0;
- arriving on a place of danger D adds D × `danger`, and a lower place after it adds nothing;
- a danger above `danger_cap` counts as the cap;
- a player-scaled area counts at the danger it had on arrival, not at the final level;
- a unique the player kills adds its level × `unique`, and so does one their ally kills;
- a unique killed by a creature that is not the player's ally, unseen by a Credit power, adds nothing;
- the first kill of a type adds its level × `first_kill`, and the second kill nothing;
- a family's first kill adds its least level, and a stronger member after it nothing;
- a quest handed in adds `quest`, and handing in a repeatable quest again adds nothing;
- an ending adds its row's `score`, and a death nothing;
- `own_score` is `None` while the run goes on.

In `graveyard.rs`: a record with `score` reads back; an older record reads `None`;
`by_score` puts the known before the unknown, and the unknown in today's order. The screen
snapshots `graveyard-screen*`, `death-screen-graveyard` and `ending-screen-loss` change.

**Homes to edit in the build PR**: `spec/06-content.md` "Saves, permadeath, the graveyard" (the
score, and that it ranks the Graveyard screen); `docs/dev/saves.md` "The graveyard" (`score`,
`by_score`); `docs/dev/screens.md` (the Graveyard screen's order and column); `docs/dev/graves.md` and
`winners-statues.md` §6's statue tests (the winners by score); the wiki's
`saving.md` "Your characters and the graveyard" (what the score counts, its generated table).

One PR: the change is small and every part needs the others to be seen.

## 6. The owner's choices

The owner approved the recommendations (2026-12-07, on #3231): "looks good to me.", then ruled
choice 2 the other way for the winners the same day.

| Question | Decided |
|---|---|
| 1. Records written before the score | (a): shown as "—", ranked after every scored entry |
| 2. The statues' order | **(a) for the winners**, the owner, 2026-12-07: "for the winner statues: highest scores survice, and the first winner -- in case space runs out", then "first winner stays on the special pedastal, others are sorted by winning score". The first winner pinned; the others by score, highest first; a record without a score below every scored one, ties the oldest first; past 171 the lowest scores are lost. Līctūn's departed keep their time order. `winners-statues.md` §4 records it |
| 3. The cap on danger reached | (a): `danger_cap = 60` in `[score]` |

The options as they were put:

**1. Records written before the score.** They keep `level`, `xp`, and (the departed) the ending's
id, but none of the other terms.

| Option | What |
|---|---|
| **(a) Unknown** (recommended) | shown as "—", ranked after every scored entry, among themselves by `xp`, `level`, `when` as today |
| (b) Partial | the ending's points only, from the stored id; the rest 0. A dead character from before scores 0 and a departed one 100, below any new character who did anything |

(a) is honest: an old record holds no score. (b) puts a made-up number on the screen.

**2. The statues' order.** The issue (2026-12-03) asks to rank "the departed / winners" by the
score too. Later, on #2678 (2026-12-07), the owner approved `docs/design/winners-statues.md`, which
places the winners by time.

| Option | What |
|---|---|
| **(b) By time, as approved** (recommended) | the score ranks only the Graveyard screen. The statues stay as built and approved: Līctūn's departed oldest first, the first winner pinned, then the newest |
| (a) By score | the statues placed by score, the first winner still pinned. A **reversal** of the owner's later decision, see below |

(b) is the owner's latest word. (a) would undo these parts of `winners-statues.md`:

- **§4, the order table**: "the newest 20 winners, the most recent first" become the 20 highest
  scores.
- **§4, "A new winner always sees their statue in town."**: under (a), a winner outside the top 20
  goes straight to a cellar. This breaks a stated promise.
- **§4 "Past five full cellars", and §1**: those not shown past 171 are "always the oldest"; under
  (a), the lowest scores.
- **§7, the owner's answer** to "What does that pin?": "The other 20 pedestals hold the newest, and
  older ones go down into the cellars".
- **§5, `bury` step 4's row**: "the rest **most recent first**".
- **§0, "This design changes nothing there"**: (a) would also reorder **Līctūn's mausoleum**,
  built in #2712, whose departed stand oldest first (`world/fixtures/graves.rs:60-67`). That
  changes built behaviour, not only a plan.

Only the first winner's pin and the words counted from the oldest would survive. Under (a), the
build PR adds `score: Option<u32>` to `world::Departed` (`world/fixtures/graveyard.rs:53`) and a
sort in `bury` step 4, and its homes to edit gain `winners-statues.md` §1, §4, §5 and §7,
`docs/dev/graves.md` (the plinths' order) and its tests (`lictun_mausoleum_tests.rs`, "oldest
first").

**3. The cap on danger reached.** Grundlēas's danger rises 1 a floor without end, so an uncapped
term lets a deep dive outrank the story's victories: with `danger = 20`, floor 100 is worth 2000
(the exile) and floor 150 worth 3000 (the duke slain). This cannot be farmed (each floor is harder
and pays once), but it can rank diving above winning.

| Option | What |
|---|---|
| **(a) `danger_cap = 60` in `[score]`** (recommended) | at most 1200, below either victory's points. 60 lies above the story's own levels (the last duke is level 40) and Hellegeat's highest (30 in all, its `max`, `content/danger.rs:79`), so it touches only an endless dive |
| (b) The cap at `MAX_DANGER`, 99 (`content/danger.rs:32`) | at most 1980, just under the exile's 2000: a deep dive plus a few uniques can outscore the exile |
| (c) No cap | a deep enough dive outscores any victory |
