# Graves and burial grounds

The run's dead (the graveyard, `docs/dev/saves.md` "The graveyard") laid to rest in a chain of
hand-made levels: Līctūn, Cēaptūn's churchyard, then crypt after crypt below it (#1258, #1682). The petrified are statues instead (`world/fixtures/graveyard.rs`).
Those who left by an ending that was a loss (the graveyard's `[[departed]]`) stand as statues on a
burial ground's plinths (#2712, design `docs/design/first-victory.md` §5.6; the showcase's
`mausoleum`). Those who left by a victory stand on Cēaptūn's pedestals (#3224, design
`docs/design/winners-statues.md`): the chain `ceaptun`.

## Modules

| Module | What it does |
|---|---|
| `content/burial.rs` | `[burial]` and the legend's marks parsed into `LevelTemplate::burial` (`Burial`), the terrain check, the chains linked (`link_chains`), `Content::burial_chain`, `Content::burial_of` |
| `world/fixtures/graves.rs` | `bury`: a level's places, plinths, and pedestals filled and its way down opened as the level is made and again on `World::set_graveyard`; `LevelState::unburied`, the level as the state hash sees it |
| `world/fixtures/graveyard.rs` | `Graveyard` (`WorldState::graveyard`): the fallen and the `Departed` (name, race, class, the ending's id, its `record` in the app's words, its `score`), each the most recent first; `World::set_graveyard` |
| `world/turn/hash.rs::levels` | serializes `WorldState::levels` through `unburied` while hashing |
| `statue.rs::Fallen` | one of the dead: `name`, `race`, `class`, `petrified`, `death`; `grave_words` ("Brakka the dwarf warrior") |
| `perception/truth.rs::epitaph` | what look mode reads on a grave the player sees or remembers |

## Writing a burial level

A burial level is an ordinary hand-made level file (`assets/campaigns/<id>/levels/<level>.toml`,
`docs/dev/content.md`) with a `[burial]` table and a few legend marks. Nothing else is needed: the
chain is found from the files, so a new crypt is one new file.

```toml
[burial]
chain = "lictun"        # the chain's id: the id of its depth-0 level, the churchyard
depth = 3               # its place: 0 the churchyard, 1 the first crypt, 2 the second, ...
epitaph = "Here lies {name}, {death}."   # optional; the default is `fixtures.epitaph`
departed_epitaphs = [                     # needed where there are plinths or pedestals
    "Here stands {name}, firm as stone at last.",
    "{name}, who {ending}",
]
```

`{name}` is the dead's name, race, and class ("Brakka the dwarf warrior", either word left out
where unknown); `{death}` how and where they died, in the Graveyard screen's words with a lower
case first letter ("killed by a kobold in Fyrdelf 3, The Ascmearc"; "taken before their time"
when unknown). The epitaph must have `{name}` and names no other role; it is a line of data,
`level:<id>.burial.epitaph`, and a fixed grave's words are `level:<id>.legend.<char>.epitaph`
(`content/data_line.rs`), so `LevelState::graves` keeps each by its key and a save's graves read
in any language (`docs/dev/localization.md` "Lines of data"). Who they were and how they died
stay the graveyard's text.

`departed_epitaphs` are the words for the departed on the level's plinths: each has `{name}`
(as above) and may have `{ending}`, the ending row's `record` with a lower case first letter, as
the app rendered it ("left the showcase by the cart road, empty-handed."; the row's own line when
the app gave none); no other role. The n-th of the departed over the chain (the oldest first)
takes line n modulo the list's length. Each is a line of data,
`level:<id>.burial.departed_epitaphs.<n>`. The lines serve whichever kind the level's plinths
hold (one kind a level): on a victors' level, n counts the winners from the oldest.

| Mark | Legend entry | Rules |
|---|---|---|
| A **place** for one of the dead | any cell of a terrain with `burial`: `grave_plot` (yard: a kerb of stones, becomes a `gravestone`), `empty_niche` (in a wall, opaque, becomes `sealed_niche`), `open_sarcophagus` (free-standing, becomes `sarcophagus`) | at least one place or plinth per level; filled in **row order** (top row first, left to right) |
| A **plinth** for one of the departed | any cell of a terrain with `burial` and `holds = "departed"`: `empty_plinth` (free-standing, becomes `departed_statue`, drawn as a statue) | filled in row order; needs `departed_epitaphs`; never opens the way down |
| A **pedestal** for one of the winners | any cell of a terrain with `burial` and `holds = "victors"`: `empty_pedestal` (free-standing, becomes `victor_statue`, bronze) | by score, the highest first, in row order; needs `departed_epitaphs`; a level of victors has no places for the fallen |
| The **first winner's pedestal** | `{ terrain = "empty_pedestal", first = true }` | one, only on a victors' pedestal of a chain's depth-0 level: the first winner ever stands there for good (`Burial::first_plinth`, not among `Burial::victor_plinths`) |
| A **fixed grave** (the town's own dead) | `{ terrain = "gravestone", epitaph = "Here lies ..." }` (or `sarcophagus`, `sealed_niche`: any `grave` terrain), one legend character each | its words exactly as written; no place for the run's dead. A `grave` terrain cell without `epitaph` is refused |
| The **way down** | `{ terrain = "floor", burial_stairs = "stairs_down" }` | one per level; its cell's own terrain (walkable, seen past, plain ground: no stairs, door, chest, or light; as roofed and as high as the stairs, so indoors `cellar_stairs`) until every place is filled (on a victors' level: until the winners outnumber the pedestals down to it), then those stairs to the next level of the chain. Required on every level but the chain's deepest |
| The **stairs up** | `{ terrain = "stairs_up", to = "<the level above>" }` | required on every level but the churchyard, `to` the level at `depth - 1` |
| A **statue place** | `{ terrain = "floor", statue_place = true }` | plain ground; kept free for statues, nothing placed yet (`Burial::statue_places`) |

A place's terrain says whom it holds: `holds = "fallen"` (the default), `"departed"`, or
`"victors"`, only on a terrain with `burial`; a level's plinths hold one kind. The departed's statue is not the petrified `statue` fixture: no
`Statue` on the cell, nothing held, not kicked to rubble; a grave (`grave = true`), whose words
look mode reads.

The burial terrain pairs (`burial = "<grave terrain>"` in `assets/data/terrain/`) are checked at
load to be the same in every rule (walkable, transparent, height, roofed, stone, bounce, muffle,
step noise, cost) and to be neither a light, stairs, door, chest, statue, station, nor
breakable: a place filled changes only what is drawn and read. A new pair needs the same.

Content checks (`ContentError` at load): places, `epitaph`, `statue_place`, or `burial_stairs`
without `[burial]`; `[burial]` in a vault; no place or plinth; an epitaph without `{name}`; a
plinth or pedestal without `departed_epitaphs`; plinths for the departed and pedestals for the
victors on one level; places for the fallen beside the victors' pedestals; `first` off a victors'
pedestal, twice on a level, or below depth 0; a `burial_stairs` whose cell and stairs differ in
`roofed` or `height`; a departed epitaph without `{name}` or naming a role but
`name` and `ending`; `holds` on a terrain without `burial`; two levels at
one depth of a chain, a gap in the depths, or a depth-0 level whose id is not the chain's; a
missing way down (but on the deepest) or stairs up.

Conventions for the crypts (the levels are the owner's to review): no `danger`, no creatures;
lit sparsely (`candles`, the `candle` light; `sconce`), a faint `ambient` (`[6, 6, 8, 0]`), a
cool `temperature`; 10 to 40 places; a few statue places; each level its own shape and story
(family vaults, an ossuary, a flooded crypt, a collapsed one, a sexton's store, a saint's
shrine). Ids `lictun_crypt_NN`, two digits.

## The chain

`content::burial::link_chains` runs once every level is read: it groups the burial levels by
`chain`, orders them by `depth`, checks the depths run 0, 1, 2, ... without a gap, and points
each way down at the next level (`BurialStairs::to`); the deepest's leads nowhere and never
opens, so the dead past its last place are not shown. Līctūn's chain: `lictun` (40 plots, ten
fixed graves by the chapel, 19 plinths in its mausoleum), `lictun_crypt_01` (family vaults, 26 places), `lictun_crypt_02`
(the bone-house, 30), `_03` (the priests' crypt, 30), `_04` (the chapmen's
vault, 26), `_05` (the sexton's store, 26), `_06` (flooded, 25),
`_07` (the children's, 24), `_08` (its roof fallen in, 31), `_09`
(a plague pit, 26), `_10` (the monks' cloister, 32), `_11`
(the old hall the English found, 27), `_12` (the house of urns, 40), `_13` (a hidden temple, 28),
`_14` (the well-house, 21), `_15` (the earth-house, 32), `_16` (a barrow, 20), `_17` (a long
barrow, 36), `_18` (the bone cave, 27), `_19` (the river cave, 24), `_20` (the first grave, 24,
the deepest); the levels are named "Līctūn crypt N" (N the file's number),
and each file's header says what it is.
Cēaptūn's chain (#3224, #3225): `ceaptun`, its square's 21 pedestals (20 and the head one,
`first`, at (45, 11)) and its way down at (63, 27) in the reeve's house (`cellar_stairs`, roofed),
then the reeve's cellars, 30 pedestals each: `ceaptun_cellar_01` (the reeve's stores),
`_02` (the tithe barn's undercroft), `_03` (the old well), `_04` (the brewers' vaults), `_05`
(the oldest cellar, cut in the rock; the deepest, no way down), named "The reeve's cellar N". The
cellars keep the crypts' conventions; the five files are the cap (171 statues).

## Burial

`world/fixtures/graves.rs::bury(state, content, level)`, from `travel.rs::instantiate_level` and
`World::set_graveyard` (for the levels made already):

1. Undo what an earlier burial did (`buried`: each changed cell's former terrain; the opened
   stairs link).
2. Cut the fixed graves' words.
3. The dead: the graveyard (most recent first) reversed, the petrified left out: the **oldest
   death first**. The level's share is those after the places of the levels above it
   (`Content::burial_of`), up to its own places; each place takes its grave terrain and the
   level's epitaph.
4. The departed: the graveyard's departed (most recent first) reversed, those whose ending row
   this content lacks or is a victory left out: the **oldest first**. The level's share is those
   after the plinths of the levels above it, up to its own plinths; each plinth takes its statue
   terrain and the n-th departed epitaph (n counted over the chain).
5. The victors (`stand_victors`): the departed whose ending row is a victory, the oldest
   first. Where the chain's head has a `first` pedestal, the oldest winner stands there, and the
   rest **by score** (`world::Departed::score`, the record's), the highest first, a winner
   without one below every score, ties the oldest first, over the chain's other pedestals in
   row order; the level's share is those after the pedestals of the levels above. Each takes the
   line n of its level's `departed_epitaphs`, n counted from the oldest winner, so a statue keeps
   its words as it moves down the chain; those past the last pedestal (the lowest scores, never
   the first) are not shown.
6. When the dead fill every place (as many or more), the way down becomes its stairs and its
   link is pushed. The departed never open it. On a victors' level the winners open it when they
   **outnumber** the pedestals down to this level (`>`), so a level below opens only when someone
   will stand in it; the dead never do.

No draw: the same graveyard lays the same dead in the same places, whenever it is given.

## Out of the state hash

`LevelState::graves` (the inscriptions) and `LevelState::buried` (the changed cells) are skipped
while hashing (`unhashed.rs::unhashed`); `hash.rs::levels` hashes each level as `LevelState::unburied`
gives it: the places empty, the way down closed and unlinked, the player's memory of them so.
A place and its grave are the same in every rule, so a replay verifies under any graveyard, unless
it steps on an opened way down (the message log says so) or takes it. Saves keep everything.

## Tests

`world/fixtures/graveyard_tests.rs` (the departed, on the showcase `mausoleum`): oldest first on
the plinths, never the dead, the petrified, a victory, or a row this content lacks; the epitaphs
cycling and those past the last plinth unshown; down the chain, never opening the way down; the
hash; a save. `content/burial_tests.rs`: the plinths' and pedestals' load checks (one kind a level, `first`,
the roofed way down).
`world/campaigns/ceaptun_statues_tests.rs`: the square's 21 pedestals (the head one at (45, 11)),
the first winner there with 1, 22, and 200 winners, the highest score on the first other
pedestal, no score below every score and ties the oldest first, the lowest score unshown on a
full square, the words kept as the statues move, only winners, the hash and a replay under any graveyard, a save,
the victors' way down shut at 21 winners, open at 22, and never opened by the dead; the five
cellars (30 pedestals each, quiet, stairs up, the fifth without a way down), each cellar's way
down opening one winner past its last pedestal, the 22nd winner in the first cellar down the
trapdoor, the cellars by score after the square, the cellars' lines kept as statues move down,
past the fifth cellar the lowest scores unshown and never the first, and the cellars' statues out
of the hash. `world/campaigns/lictun_tests.rs`: the way in and out (the player put on the yard's cell by
`goto:`), the sexton, the chain and the crypts' shape (quiet, 10 to 40 places, statue places,
stairs up), the ten fixed graves and forty plots, the dead laid oldest first without the
petrified, the way down opening when full (not one short), each crypt filled in turn (reached by
`travel`) down to the deepest (whose way down never opens), the hash under any graveyard, a
graveyard given late and taken away, a save, each its own test, the view snapshot
`lictun_arrival`, and a replay verified without the graveyard. `world/campaigns/lictun_mausoleum_tests.rs`: Līctūn's nineteen
plinths under the roof and the named door, the departed oldest first and never the dead, no
victory or unknown row, the six lines cycling and those past the last plinth unshown, the hash, a
save, and the departed given late and taken away. `content/tests.rs`: the loader's refusals. `ui/look.rs`:
`a_gravestone_reads_its_inscription`.

Dev: `cargo dev-cli dump --fallen Name:race:class,...` (docs/dev/cli.md) lays a long list, and
`--departed Name:race:class:ending,...` stands the departed (`--scenario mausoleum`; a winner,
`Ealdred:human:warrior:over_beorggeat:4200`, on Cēaptūn's square by its score, `--scenario
ceaptun`); the `truth`
layer lists every grave's and statue's words.
