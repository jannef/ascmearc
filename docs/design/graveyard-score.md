# Ascmearc — A score per character for the graveyard

Design document (2026-12-07) for #2679, pending the owner's approval (merging this PR approves
it). Written against `origin/main` at afad83a31. Nothing here is built.

The owner (2026-12-03): "generate a **score per character** and use it to rank the graveyard (and
the departed / winners, #2678, #2665), instead of listing characters by experience."

This file answers the issue's four questions and nothing more: what earns score, where its
numbers live, where it is shown, and what happens to the records already written.

## 1. Summary

A run's score is **five terms, each a milestone or a first**. None of them grows by repeating
anything, so the score needs no anti-farming limit:

| Term | Reads | Why it cannot be farmed |
|---|---|---|
| **Danger reached** | the highest danger of any level the player arrived on, × `danger` | a maximum, not a sum |
| **Uniques slain** | each unique creature type the player killed: its `level` × `unique` | a unique dies once a run |
| **Creature types first slain** | each creature type whose first kill has paid discovery XP: its `level` × `first_kill` | a set of types, each counted once |
| **Quests done** | each quest done at least once × `quest` | a repeatable quest counts once |
| **The ending** | the ending row's `score`; a death has none | one ending a run |

The score is computed in the core when the run ends, written into the graveyard record beside
`xp`, and ranks the Graveyard screen in place of experience. Records written before it have no
score: they are shown as unknown and ranked after every scored one (§6, owner's choice 1).

## 2. What earns score, and what does not

Every input already exists in the run's state but one, the danger reached:

| Input | Where it is today |
|---|---|
| Uniques the player killed | `Quests::kills` (`world/people/quest.rs:118`, tallied by `tally_kill`, `:1149`, the player's own kills only): the player's kills by level and creature type. A type with `unique = true` (`assets/campaigns/ascmearc/data/creatures/ordgar.toml:15`) and a tally of 1 or more. `Quests::slain` is not used: it holds uniques dead **at any hand** (`:122`), and the score is the player's own |
| Creature types first slain | `Discovered::kills` (`world/character/experience.rs:125`), the types whose first kill has paid its discovery XP (`earn_kill_at`, `:165`; the player's kill or an ally's, as discovery XP counts it) |
| Quests done | `Quests::records` (`world/people/quest.rs:115`): a `QuestRecord` with `completed >= 1` (`:71`; raised by `quest_done.rs:26`). `Failed` counts nothing. The `[errand]` is no quest (`assets/data/endings.toml`), and the ending pays for it |
| The ending | `World::ending()`, the row taken (`content/ending.rs:44`, `EndingDef`) |
| Each type's `level` | the creature file's `level` (`ordgar.toml:11`, 10; the last duke 40, `last_duke.toml`) |
| **Danger reached** | **not stored**. `discover_level` (`world/character/experience.rs:191`) reads `Content::floor_danger` on each first arrival to pay arrival XP, then forgets it. A visited level's danger cannot be read again at the end: a player-scaled area's moves with the player's level (`content/danger.rs:58`, `PlayerScale`), and an endless floor is gone when left (`Content::is_endless_floor`). So `discover_level` keeps the highest in one new field (§5) |

Danger reached reads **danger, never depth**: the same `floor_danger` that arrival XP reads, so
the levels without a danger (the towns, the crypts, the overworld and its local areas) add nothing.
A player-scaled area adds at most its `max` (`PlayerScale::max`), so levelling up does not raise
it without end.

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
| `unique`, per level of each unique the player slew | 10 | `[score]` |
| `first_kill`, per level of each creature type first slain | 1 | `[score]` |
| `quest`, per quest done | 50 | `[score]` |
| `the_road_home` (loss) | 100 | `beorggeat.toml` |
| `the_ring_in_exile` (victory, rank 1) | 2000 | `beorggeat.toml` |
| `over_beorggeat` (victory, rank 2) | 3000 | `beorggeat.toml` |

For scale: a character who reached danger 20, slew Ordgar (level 10), killed 40 types of average
level 8, and did 3 quests scores 20 × 20 + 10 × 10 + 320 + 3 × 50 = 970. One who carried the ring
out with the duke slain (level 40) after reaching danger 40 scores at least 800 + 400 + 3000 =
4200.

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
| **Statues** (Līctūn's mausoleum; Cēaptūn's square and cellars, `docs/design/winners-statues.md`) | placed by time: the departed oldest first (`world/fixtures/graves.rs`, `bury` step 4); the winners the first ever pinned, then the newest | owner's choice 2 (§6) |

The number is never cut into a statue's words: in the world, the game stays vague.

## 5. What changes

**Data**: the `[score]` table (4 numbers); `score` on the three Ascmearc ending rows; the field's
line in `endings.toml`'s reference; the score line and the "—" in `assets/lang/en` and `fi`.

**Code**, counted:

| Change | Size |
|---|---|
| `Progress::peak_danger: u32` (`world/character/experience.rs:33`), saved and hashed, left out while 0; `discover_level` keeps the highest `floor_danger` before it returns on no gain | 1 field, 1 line |
| `[score]` read into the experience rules; `EndingDef::score: u32`, default 0 | 4 numbers, 1 field |
| `World::score() -> u32`, the five terms of §1, in a new `world/character/score.rs` | 1 function |
| `PerceptionView::own_score() -> Option<u32>`: the score once the run has ended (death or ending), `None` while it goes on. The end screens read it as they read `own_experience` (`perception/view.rs:253`) | 1 accessor |
| `graveyard::Fallen` and `Departed` (`crates/ascmearc/src/graveyard.rs:43`, `:159`) gain `score: Option<u32>`, written by `of_death` and `of_ending` from `own_score`, absent when unknown. The lenient reader already defaults a missing field (`docs/dev/saves.md` "The graveyard") | 2 fields |
| `graveyard::by_score` replaces `by_experience`; `GraveyardScreen::new` sorts the same way | 1 sort, renamed |
| Only with choice 2 (a): `world::Departed` (`world/fixtures/graveyard.rs:53`) gains `score: Option<u32>`, and `bury` step 4 orders by it | 1 field, 1 sort |

No new system, file, or store. The graveyard file stays the one deliberate exception to version
pinning: `score` is a new field, never renamed or re-meant.

**Determinism**: the score is a pure function of the run's state, and `peak_danger` is set by the
same arrival that pays arrival XP, so replays verify. The graveyard lists and what `bury` does with
them stay out of the state hash (`docs/dev/graves.md` "Out of the state hash"), so ordering the
statues by score changes no hash.

**Tests**, written before the code, one behaviour each (`world/character/score_tests.rs`, reaching
the state with dev actions):

- a fresh character scores 0;
- arriving on a level of danger D adds D × `danger`, and a lower level after it adds nothing;
- killing a unique adds its level × `unique`; a unique slain by someone else adds nothing;
- the first kill of a type adds its level × `first_kill`, and the second kill nothing;
- a quest done adds `quest`, and doing a repeatable quest again adds nothing;
- an ending adds its row's `score`, and a death nothing;
- `own_score` is `None` while the run goes on.

In `graveyard.rs`: a record with `score` reads back; an older record reads `None`;
`by_score` puts the known before the unknown, and the unknown in today's order. The screen
snapshots `graveyard-screen*`, `death-screen-graveyard` and `ending-screen-loss` change.

**Homes to edit in the build PR**: `spec/06-content.md` "Saves, permadeath, the graveyard" (the
score, and that it ranks the graveyard); `docs/dev/saves.md` "The graveyard" (`score`,
`by_score`); `docs/dev/screens.md` (the Graveyard screen's order and column); `docs/dev/graves.md`
(the statues' order, with choice 2 (a)); the wiki's `saving.md` "Your characters and the
graveyard" (what the score counts, its generated table).

One PR: the change is small and every part needs the others to be seen.

## 6. Choices for the owner

**1. Records written before the score.** They keep `level`, `xp`, and (the departed) the ending's
id, but none of the other terms.

| Option | What |
|---|---|
| **(a) Unknown** (recommended) | shown as "—", ranked after every scored entry, among themselves by `xp`, `level`, `when` as today |
| (b) Partial | the ending's points only, from the stored id; the rest 0. A dead character from before scores 0 and a departed one 100, below any new character who did anything |

(a) is honest: an old record holds no score. (b) puts a made-up number on the screen.

**2. The statues' order.** The issue asks to rank "the departed / winners" by the score too.
Today they are placed by time.

| Option | Līctūn's mausoleum (the departed) | Cēaptūn's square and cellars (the winners) |
|---|---|---|
| **(a) By score** (recommended) | the highest score on the first plinth, in row order | the first winner ever still on the head pedestal (the owner, #2678); the 20 other square pedestals hold the 20 highest scores, the cellars the rest by score |
| (b) By time, as approved | oldest first (unchanged) | the first winner pinned, then the newest (unchanged, `winners-statues.md` §4) |

(a) is what the issue asks, and it costs one field and one sort (§5). Under (a), a new winner
whose score is not among the 20 best stands in a cellar, not on the square. Ties go to the most
recent. A statue keeps its words as it moves, because its line is still counted from the oldest
(`winners-statues.md` §5).
