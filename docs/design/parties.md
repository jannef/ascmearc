# Random encounters are parties in the world

For #3932; it replaces §9.8 of `continuous-world.md`. Today the map asks a question when somebody
is met, and the walk meets nobody. Now the same roll brings a party onto the land, out of sight, and
it walks to where the player is. Sight, noise, and noticing decide the rest. Some bands grow.

## What there is today

- `World::encounter_roll` rolls after a map step, and `World::watch_roll` on each turn of a rest, a
  forage, or a work on the map (`world/levels/encounter.rs`). `World::odds` refuses every other
  level, so **on the walk nothing is rolled**: a square there holds only its deer and its beast
  (`data/lands.toml`).
- A fight, a hail, or a hunt on the map already puts real creatures on the walk, and the run keeps
  them as a `Party { entry, area, members }` in `WorldState::parties`. The design extends this.
- **There are no adventurer parties** in the code, the data, or any design, so nothing of theirs can
  be reused. Here they are the last slice and question 2.

## 1. What a party is

**In the data:** an entry of a campaign's `data/encounters/*.toml`, as now. One new field,
`grows = true`, makes the entry a **band**. Every other entry is **one-off**: rolled when it is met,
then left as ordinary creatures. **In the save:** `Party` as it is, with one new field, `met`, the
time it was last met.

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
4. There they stay, on a short beat as a spawned creature has, and freeze out of focus as all do.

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

## 4. How a band grows

Time stands still where it is left, so **its growth is worked out when it is next drawn**, from the
days gone by. New numbers in `data/encounters.toml`: `[grow]` with `every_days = 7` and `most = 8`.

- **Levels:** one for each 7 days since its table first applied (day 30 for the orcs), at most 8. A
  new band starts at that level too. The rules are the animal companion's (`[growth]` in
  `data/companions.toml`), read through `Actor::grade_above`, which gets a second source.
- **Losses:** the dead stay dead. One recruit joins for each 7 days since `met`, up to the most the
  entry's dice allow. After a day the wounded are healed.
- **Gear:** survivors keep theirs, and what they have picked up. A recruit's is rolled at the band's
  level.
- **Where:** a band is met again wherever its entry is drawn. The same creatures are moved there.
- **Wiped out**, it is forgotten, as today, and the next draw makes a new band.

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
| P2 | The walk: placing, the post, the slow rest; wiki, spec | §9.8 of `continuous-world.md` | on the walk, a rigged roll puts a party out of sight, and its lead reaches the cell where the player stood |
| P3 | Bands: `grows`, `met`, `[grow]`; wiki | the two `_night` entries | a band of four that lost two and is drawn again 14 days later in another square has the two survivors, two recruits, and two levels more |
| P4 | Adventurers, if the owner wants them: content only | this document | none (content) |

Each needs the one before it. If P4 is refused, P3 deletes this document.

## Questions for the owner

1. **Does the map keep its question?** Recommended: yes. Without it every herd of deer would bring
   the player down onto the land.
2. **Adventurers?** Recommended: yes, one band of the Weyfarers' Gilde on the roads, peaceful, which
   grows as the others do. It needs new creatures and a few lines of talk.
3. **How fast do bands grow?** Recommended: a level a week, eight at most: footpads of level 6 are
   at level 10 after four weeks and stop at 14.
4. **Does the road get a rest when a band is wiped out?** Recommended: no, a new band comes with the
   next draw, so that a walk meets as many as today.
