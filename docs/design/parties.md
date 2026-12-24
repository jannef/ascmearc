# Random encounters are parties in the world

For #3932. Today the map asks a question when somebody is met, and the walk meets nobody. Now the
same roll brings a party onto the land, out of sight, and it walks to where the player is. Sight,
noise, and noticing decide the rest. Some bands grow.

## What there is today

- `World::encounter_roll` rolls after a map step, and `World::watch_roll` on each turn of a rest, a
  forage, or a work on the map (`world/levels/encounter.rs`). `World::odds` refuses every other
  level, so **on the walk nothing is rolled**: a square there holds only its deer and its beast
  (`data/lands.toml`).
- A fight, a hail, or a hunt on the map already puts real creatures on the walk, and the run keeps
  them as a `Party { entry, area, members }` in `WorldState::parties`. The design extends this.
- **There are no adventurer parties** in the code, the data, or any design, so nothing of theirs can
  be reused. Here they are the last slice (§4a).

## 1. What a party is

**In the data:** an entry of a campaign's `data/encounters/*.toml`, as now. One new field,
`grows = true`, makes the entry a **band**. Every other entry is **one-off**: rolled when it is met,
then left as ordinary creatures. **In the save:** `Party` as it is, with one new field, `met`, the
time it was last met and got away, or was got away from.

| Entries | Kind | Why |
|---|---|---|
| `road_footpads`, `woods_footpads`, `orc_raiders` | band | people who live by raiding, met all through a run |
| `wystan_archers`, `fen_cultists` | one-off | they belong to a quest and go with it |
| Every other: kobolds, goblins, beasts, the dead, travellers | one-off | one entry stands for many groups, or they have no life to follow |

`road_footpads_night` and `orc_raiders_night` go: the bowmen and the warg join the day's entry, so
that each band is one entry. The night no longer changes who is in it.

## 2. How a party comes to the player

**One roll, by time.** `watch_roll` rolls for everything: a map step, each turn on the walk, a rest,
a forage, a work. The rates per hour, the phases, the tables, and the quarter rate at rest stay. The
same rate for the same hours meets as many as today; only time counts, so stepping back and forth
gains nothing; the draws come from the saved `encounters` stream, so they are deterministic.

**On the walk**, when the roll succeeds:

1. The entry is drawn as today. If members of its party are on loaded land, nobody new comes.
2. The party is placed 30 to 50 cells from the player, ahead along their last step, on free cells
   they cannot see and which can be reached on foot. With no such cell ahead, any side will do; with
   none at all, nobody comes.
3. Each member's `Mind::post` is set to a free cell at the player's place. A creature with nothing
   else to do already walks back to its post (`ai.rs`), so **no new behaviour is written**.
4. There they stay, on a short beat as a spawned creature has, and freeze out of focus as all do;
   those who mean no harm go back where they came from after a while (`[coming]` `leaves_after`).

A player who walks on meets them about halfway; one who stands still is walked up to. Nothing is
rolled in a town's or another location's square. **On the map** the roll ends in today's question.

**How many.** Computed from the tables, before any quest and before a hidden place is found.
Twelve hours by day are 60 squares on foot or 48 on the map (fewer over slow land); at night the
rate is double.

| Land | An hour | 12 hours | A square on the map | A square on foot |
|---|---:|---:|---:|---:|
| Road | 1 % | 0.12 | 0.25 % | 0.2 % |
| Farmland | 2 % | 0.24 | 0.56 % | 0.44 % |
| Plains, grassland | 3 % | 0.36 | 0.75 % | 0.6 % |
| Forest, hills | 5 % | 0.60 | 1.25 %, 1.31 % | 1 %, 1.05 % |
| Dense forest, swamp | 8 % | 0.96 | 2 %, 2.3 % | 1.6 %, 1.84 % |

The surface has no danger number; the tables set it. The danger here is the mean level of a hostile
party's strongest member:

| Country | Hostile, by day | Danger by day | Danger at night |
|---|---:|---:|---:|
| The vales, open land | 69 % (hills 60 %) | 2.7 | 2.7 |
| Holegnwudu, Lindwudu, the vales' woods | 50 % | 3.2 | 4.1 |
| Roads | 42 to 50 % | 4.8 | 5.4 |
| Hlāwdūn | all | 2.7 | 4.0 |
| Micelfenn | all | 4.0 | 5.4 |
| Ascdūn | all | 4.7 | 6.0 |
| Dēopholt, Deorcholt | all | 5.8 | 5.6 |

The new way keeps both tables; the merged entries move the roads' figures a little. The walk, which
has no meetings now, gets the map's number, less the few rolls that find no cell or no one new.

## 3. What stays of today's meeting

| Today | On the walk | On the map |
|---|---|---|
| The question and its choices | gone: the player sees them and does as they like | stays: a step is 15 minutes, and there is nothing to see |
| The two lookouts | gone: `notice.rs` makes the same check both ways, at every look | stay |
| Ambush, by either side | whoever has not noticed the other takes a sneak attack, as in a dungeon | stays |
| Slipping away | walk round them, or run | stays |
| Talking past (Bluff) | not offered | stays |
| A known party | it is where it was left | stays: one-off in its square, a band anywhere |
| The roll at rest, forage, and work | the same roll; they walk up to the player, and what stops a rest today stops it | stays |

A resting player's world runs slower away from them (`stride.rs`), and a party on its way must not:
`World::away` asks about the post as it asks about the last place seen.

## 4. How a band keeps up with the player

The owner: a band stays near the player's level; one the player knows does a little better. Time
stands still where a band is left, so all of it is **worked out when the band is next drawn**. New
numbers in `data/encounters.toml`, `[band]`: `known = 2`, `recruit_days = 7`, `rest_days = 4`.

- **Levels:** the strongest member is brought to the player's level, the others by as many levels.
  A **known** band, one the player has met and either side got away from, is brought `known` levels
  higher. A band never sinks: below its creatures' own level it stays at theirs, and what it has
  gained it keeps. The rules are the animal companion's (`[growth]` in `data/companions.toml`), read
  through `Actor::grade_above`, which gets a second source.
- **Losses:** the dead stay dead. One recruit joins for each `recruit_days` since `met`, up to the
  most the entry's dice allow. After a day the wounded are healed.
- **Gear:** survivors keep theirs, and what they have picked up. A recruit's is rolled at the band's
  level.
- **Where:** a band is met again wherever its entry is drawn. The same creatures are moved there.
- **Wiped out**, it is forgotten, and its entry is not drawn again for `rest_days`: the draw finds
  nobody, so the road is quieter. Then a new band comes, not known.

## 4a. The rivals

The owner: adventurers are **rivals, and hostile**: a band of three or four with classes of their own
(a fighter, a caster, a thief or an archer), after the ring as the player is. One of them shouts a
line as they first see the player ("The ring is mine!"), from a list in the data, others when they
are known. They are a band by §4's rules, met on the roads and in the open land.

## 5. The underground

**Parties do not walk there.** A dungeon's floors have their own creatures, and more keep coming
(`spawn.rs`); open rock has no way to walk along. The roll is made on `world:0` alone. A party that
hunts the player follows them down a stair by today's rule.

## 6. What it costs

Computed, not measured. Each PR runs `cargo xtask bench-turns` before and after, and no row may get
more than 5 % slower; the one to watch is `walk`.

- **A turn on the walk:** one draw. The weather, the sun, and the tables are read only when the draw
  is under the highest chance the data allow: 24 % an hour, so about one turn in 2,500.
- **A party that comes:** one flood of the land within 52 cells of the player, 11,025 cells at most,
  less than once an hour on average.
- **While it is about:** its members, six at most in today's tables, each with a path search a turn
  as it walks. P2 times `walk` with a party on its way too.

## 7. Slices

| | PR | Deletes | First red test |
|---|---|---|---|
| P1 | One roll by time, the map's step included | `encounter_roll`, `encounter_step`, `Underway::step` | on farmland a map step and a forage of the same length have the same chance (the step's is rounded down now) |
| P2 | The walk: placing, the post, the slow rest; wiki, spec | — | on the walk, a rigged roll puts a party out of sight, and its lead reaches the cell where the player stood |
| P3 | Bands: `grows`, `met`, `[band]`; wiki | the two `_night` entries | a band of four that lost two and is drawn again 14 days later in another square has the two survivors and two recruits, its strongest two levels above the player |
| P4 | The rivals: creatures, gear, lines in both languages; wiki | this document | a rival shouts once as they first see the player |

Each needs the one before it.

## Decided by the owner (2026-12-24)

1. The map keeps its question, and parties are met on foot in the continuous world too.
2. Adventurers are hostile rivals who shout a line on meeting.
3. Bands stay round the player's level; a known one does a little better.
4. A road rests for a few days at least after its band is wiped out.
