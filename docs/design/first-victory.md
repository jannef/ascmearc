# Ascmearc — The first victory: the ducal ring, carried out over Beorggeat

Design document (2026-12-03) for #2645, **pending the owner's approval** (merging this PR
approves it). Written against `origin/main` at 7b7eefeaf, rewritten after the owner's decisions
of 2026-12-03 on the PR (which replaced the open questions) and the owner's answers to them
(2026-12-03; none is left open, §12). Nothing here is built; §11 cuts it into slices. The
castle's floors are the level-generators design's (#2640, draft #2642, §3.1
"The castle"); this file gives the place its story, its lord, and its ring, and none of its
floors.

## Contents

1. The owner's decisions (fixed)
2. Summary
3. The errand: how the player learns why they came
4. The ring
5. Beorggeat: leaving ends the run
6. Endings as data
7. The epilogue
8. The last duke
9. The march talks: the snow lines rewritten, and his presence
10. The wiki
11. Homes of the facts, and the slices
12. Open questions

## 1. The owner's decisions (fixed)

From #2645 and the PR (both 2026-12-03), not re-decided here:

- **The castle**: the seat of the last Duke of Ascmearc, in the **south-east corner** of the map,
  on the map from the start (no hidden entrance for now). The boss floor is about **danger 40**.
  Its floors use the castle recipe of #2642.
- **The duke**: the last of his line, where it counts; rumours of pretenders and of bastards'
  descendants. A cursed, tragic undead lord, bound to his castle and his crimes. He betrayed his
  oaths and failed to keep the sacred order of the realm; evil now leaks up from deep beneath
  the surface, where it used to be sealed. There has been no duke for a long time, which is why
  a reeve runs the region. An undead with a mind. **Immune to petrification.**
- **The ring**: the **ducal ring of Ascmearc**, a trophy he carries. Finding it is the initial
  quest. A unique-quality item with strong effects, one of them **immunity to petrification**.
  "If a thief steals it, more power to them. If the player gives it away, sucks to suck."
- **Beorggeat is simply open.** The snow lore is rewritten to match. **Leaving by it ends the
  run: with the ring it is a victory, without it a loss** (the character lives on: "can live with
  their life").
- **A special victory**: leaving with the ring **while the duke still lives** (not the ultimate
  one), for example hunted forever by his servants, living in exile.
- **An epilogue story generator**, like the background story: with the ring the character can,
  for example, become the new duke.
- **No second ring**: no machinery against duplicates.
- **No softlock remains**: leaving is always possible, so a lost ring closes nothing. The `fated`
  machinery of the earlier draft is dropped; uniques keep their existing protection, and #2667's
  rule covers forgotten floors (everything lost there appears in a pile in Sister Hild's temple).
- **The ring is a quest object** (the owner, 2026-12-03: "remember to mark the ring as a quest
  item too just to be sure"): once the player holds it, every quest-object rule protects it (§4.3).
  Taking it *from the duke* stays open to anyone: he is not the player.
- Better victories come later and set right what the duke broke (the seals, #2640). The victory
  needs no NPC (2026-11-29); numbers in data; player text in `assets/lang/` (en and fi).
- **The exile ranks lower** than the duke slain, though it is the rarer (answer to the former §12).
- **The castle on the island** near (113, 56) with the causeway (§8.2): settled.
- **Who left without the ring** stands in Līctūn's **mausoleum as a statue, not a grave**; the
  epitaphs may mock their cowardice (§5.6). **Winners** are shown elsewhere, a gallery of their
  own: a separate design, #2678, out of scope here; the `[[departed]]` record (§5.5) keeps what it
  needs.
- Deferred (#196): access to the castle barred by evil mists. This design leaves the gate open
  and does not build toward them.

## 2. Summary

| Piece | Decision | Where |
|---|---|---|
| Why the player came | the opening story's last chapter, `errand`, says it in the character's own way; the arrival line and the quest log say it plainly | §3 |
| The ring | a campaign unique (`ducal_ring`, a gold ring) with strong affixes and a ward against Stiffening; the duke carries it; a quest object (`quest = true`), so the quest-object rules protect it once the player holds it | §4 |
| Beorggeat | open: `<` on the pass always asks the one dialog, then `depart` ends the run with the best ending met | §5 |
| Endings | rows of `data/endings/`, ranked: leave without the ring (a loss), with the ring while the duke lives (exile), with the ring and the duke slain (the new duke). Later victories are new rows | §6 |
| The epilogue | the opening story's machinery, told again at the end: chapters of lines chosen by the ending and by who the character is and what they did | §7 |
| The end | one end screen for every ending (the death screen's frame); the save deleted; a `[[departed]]` record in the graveyard file, never buried | §5.3 to §5.5 |
| The departed | who left without the ring: a statue in Līctūn's mausoleum, its epitaph mocking; winners: #2678's gallery | §5.6 |
| The duke | a unique campaign creature, sapient, undead, immune to Stiffening, carrying the ring, keeping to his hall (`budge = "never"`) | §8 |
| The snow | every line that says the pass is shut is rewritten so it can be crossed | §9.1 |

## 3. The errand: how the player learns why they came

Three places tell it, from the most personal to the plainest. None needs a person in the march.

### 3.1 The story's last chapter

The story screen opens once as a run begins (`screens::on_run_start`, `docs/dev/background.md`).
The Ascmearc has one chapter of its own, `road` (`data/background/08-road.toml`, paragraph 4).
Add a second, **`errand`** (`data/background/09-errand.toml`, paragraph 4, after the road), whose
lines are each a reason to want the ring, told for who the character is:

- a plain line any character fits: someone beyond the mountains pays well for the ring of a dead
  duchy, and the character took the job;
- lines with a `when` by class or alignment band: a paladin sent to bring the token of a broken
  oath home to the order that witnessed it; a thief after the one prize in the march worth the
  climb; a scholar who read that the dukes' ring was the seal of the march;
- a line for a pretender's agent, so the rumours of §9.2 have someone at the table. It sets the
  tag `pretender`, which the epilogue reads (§7.3).

No effects (no gold, no items), every line common. The implementers write the pool; the owner
reviews the texts. A run on the scenario's own character (`--scenario` alone, tests) tells no
story; §3.3 covers it.

### 3.2 The arrival line

The scenario's `arrival` (`scenarios/ascmearc.toml`) gains a sentence: *"The pass opens on the
Ascmearc. Far to the east, Fyrbeorg smokes. Somewhere in the south-east the last duke keeps his
ring."* The campaign's `description` (the New run heading in a developer build) is rewritten
too (§9.1).

### 3.3 The quest log's first entry

The log (`q`) lists the errand first from the first turn, while the run lasts. It is **not a
`QuestDef`**: it has no giver and no turn-in. The precedent is the patron's commission
(`QuestKind::Commission`, `docs/dev/quests.md`): a log entry that is no quest, so nothing that
tallies quests (experience, the guild's ranks, goodwill, `completed`) sees it. Add
`QuestKind::Errand` beside it (`#[serde(skip_deserializing)]`, never in a quest file), filled by
`PerceptionView::quests` from the campaign's errand table (§6.1), listed before the active
quests. Its status depends only on whether the player carries the item it names (the pack or
worn; the player's own pack is theirs to know):

| | Objective | Status |
|---|---|---|
| Not carried | "Find the ducal ring of Ascmearc, which the last duke keeps, and carry it out over Beorggeat." | "You have not found the ring." |
| Carried | the same | "You carry the ring. Beorggeat lies open to the west." |

With its `where`: "The duke's seat stands in the south-east of the march." The `quests` dump
layer lists it (kind `errand`).

## 4. The ring

### 4.1 The item

A campaign unique, `assets/campaigns/ascmearc/data/uniques/ducal_ring.toml`, written as every
unique is (`docs/dev/magic-items.md` "Unique items"; a unique follows no affix rule):

```toml
[[unique]]
id = "ducal_ring"
name = "the Ducal Ring of Ascmearc"
object = "ducal_ring"            # its own object, as the chalice has: no loot frequency
quest = true                    # a quest object (§4.3)
level = 40                      # the hall's danger (item-level-40 design)
affixes = ["...", "..."]        # strong: a lord's bearing (Presence, Willpower), Protection
resist = { necrotic = 50 }      # e.g.: what leaks up from below
power = { ward = "stiffening", message = "The stone finds no hold on you.", phrase = "No stone takes its wearer." }
lore = "..."
```

**Immunity to petrification is a ward.** Turning to stone is the Stiffening status
(`assets/data/status/050-stiffening.toml`: `kills_at_max`, `statue`), laid by a basilisk's
gaze, a cockatrice's bite, a gorgon's breath. A unique's `power = { ward = "<status>" }`
(`content/unique.rs`, `Power::Ward`) makes its wearer never suffer that status: `World::afflict`
refuses it and says `message`. The Brosinga Mene (`poisoned`), the Turncoat (`frightened`), and
Sigeric's Star (`transfixed`) already do it, so the ring needs no new code. A unique has one
`power`; its other strong effects are affixes, `resist`, and `immune` (damage types only). The
content PR sets the values; the wiki's uniques table states them. **No curse.**

**Its own object.** `ducal_ring` is a campaign object (`data/objects/ducal_ring.toml`, a gold
ring's glyph, colour, slot, and kind) with no loot `frequency` and `value = 0`, as the quest
objects are (`silver_chalice.toml`): loot never rolls one, and a quest-object rule keyed on the
object never reaches an ordinary gold ring.

### 4.2 Where it is, and who may take it

Placed once, by the duke's gear line, in the syntax of the wanted's (`herrick.toml`'s Turncoat):
`[[creature.gear]] chance = 100, one_of = ["unique:ducal_ring"], keep = "carry"`. Not in the
drop pool (no `pool = true`), named by no quest, reward, or offer. The duke is unique and placed
once a run, so there is one ring; nothing more is checked.

**Carried, not worn** (the owner: "a trophy he carries"), so it is one of his pockets: Steal and
the pilfering blows can lift it (`world/skills/steal.rs::pockets`, `world/combat/pilfer.rs`).
The cost: the duke does not have the ring's effects. His own immunity to Stiffening is his
(§8.1).

While the duke holds it, anyone may take it: the player's Steal and blows, an ally's, a thief's
(the owner: "if a thief steals it, more power to them"). Once the player holds it, the
quest-object rules apply (§4.3): no creature steals it from the player, no keeper buys it, it
cannot be thrown, and no altar takes it. The player may still give it to an ally or an escort,
drop it, or leave it anywhere ("if the player gives it away, sucks to suck"). Losing it costs the
victory, never the way out (§5).

### 4.3 A quest object: what protects it

**How it is marked.** Today a quest object is what a quest's `hand_in` names
(`World::quest_objects`, `world/combat/item_damage.rs`); no quest names the ring. So a unique
gains one key, `quest = true` (`content/unique.rs`, `Unique::quest`, default false), and
`World::quest_objects` adds the object of every unique so marked, always (no quest completes it).
Every rule that reads the quest-object set then covers the ring, with no rule of its own:

- **Item damage and ruin**: never harmed (acid, rust, fire, ruin, a failed temper, soaked paper;
  `magic::worked::protected`, which a unique already passes on `Stack::is_unique`), never crafted
  (Temper, Whittle, Set, Salvage, Cut, Enchanting, recipes refuse it).
- **Sacrifice**: no altar takes it (`world/faith/sacrifice.rs`, which already refuses uniques),
  so no tithe does either.
- **Sale and throwing**: refused, as for every quest object.
- **Theft**: never stolen from the player, by any thief, risen or not (#2672).
- **A forgotten floor** (Grundlēas, a Pit's floors: `World::forget_floor`,
  `world/levels/endless.rs`): by the owner's rule in #2667 (PR #2696, `world/levels/forgotten.rs`),
  a quest object lost there turns up on the altar step of Sister Hild's temple, the Mynster in
  Cēaptūn. Its own object with no loot `frequency` (§4.1) passes #2696's filter.

Nothing guards it while the duke holds it: those rules protect what the player has.

### 4.4 Tests

`world/campaigns/ducal_ring_tests.rs` (V4): the wearer refuses Stiffening from a basilisk's
gaze and does not turn to stone; the duke killed by a blow, a spell, or a trap leaves the ring
where he dies; the player's Steal on the duke can lift it; it is among `World::quest_objects`
from the start; a thief does not take it from the player; a keeper will not buy it; left on a
forgotten floor it lies on the altar step.

## 5. Beorggeat: leaving ends the run

### 5.1 The pass is open

Beorggeat stays one cell of `mountain_pass` with no stairs. What changes is that `<` on it
(`Action::Ascend`: up and over, the way the player came down; refused there today,
`travel.rs::take_stairs`) leaves the march. The snow is still there, as the game says, but it
can be crossed (§9.1). The calendar plays no part: no month opens or shuts the pass.

### 5.2 What the player does

- **`<` on the pass** always offers an ending: the best row met at this cell (§6.2). The
  lowest row, the loss, has no condition, so one is always met.
- The client asks the dialog with that row's words (§5.3); confirmed, it sends
  **`Action::Depart`** (replay text `depart`, priced as `Stairs`), and core finds the best row
  met again and ends the run with it.
- The client knows what to ask from the perception: `PerceptionView::departure`, the row offered
  at the player's cell or none, computed by core from the cell, the pack, and the run's deeds.
  The client names no ending and reads no ground truth.
- `Action::Depart` where no row's place is the player's cell is refused with no time, so a
  replay or the CLI cannot end a run anywhere else. `<` on a cell no row names is refused as
  today.

### 5.3 The dialog

The one parameterized dialog (`ui/dialog_screen.rs`, `Dialog::yes_no`): title **Beorggeat**,
the row's `ask` as its text, options **Leave the Ascmearc** (`y`) and **Stay** (`n`, Esc; the
safe option, selected first). Not `required`. The title and options are UI lines in
`assets/lang/`; the text is the row's. A loss says plainly what it costs: "Leave the Ascmearc
over Beorggeat without the ducal ring? Your errand fails, and your road in the march ends here."
A text snapshot case for the loss and one victory in `ui/screen_snapshots.rs`
(`depart-dialog-loss`, `depart-dialog`).

### 5.4 What ends

`Action::Depart` sets **`World::ending`** (`Option<Ending>`, saved, beside `World::death` and
shaped like `Death`: the turn, the time, the place, the row's id) and tells the epilogue
(`Ending::told`, §7). The turn ends there; no creature acts after it.

**`World::run_over()`** (death or ending) is the one test of "is the run still going", and every
seam that decides it reads it instead of `death()`/`state.death`: `save.rs`'s `save_run` (about
line 204) and its second check (about 394), `ui/parting.rs` (40), `ui/encounter.rs` (56), the
guards in `ui/screens.rs` (`on_run_start`, `on_level_up`), the loops in `client.rs` (1148),
`dump/json.rs` (127) and `dump/mod.rs` (141), and core's refusal of actions after the end. The
other reads of `death` (about 150, the mid-turn guards) stay: `Depart` ends the turn, so none of
them runs after it. What means the death itself (the death screen, the graveyard's
`[[fallen]]`, the burning) keeps reading `death`.

`screens::on_ending` (beside `on_death`, before `on_level_up`) opens the end screen and, as on
death, deletes the character's save, summary, and snapshot (`SaveStore::delete_character`);
`save_run` never writes an ended run. There is no "keep playing". A replay ends on it as on a
death, and `replay --verify` checks it (the epilogue's lines included).

### 5.5 The end screen and the record

One screen for every ending, victory or loss: the death screen's frame (frosted panel;
`docs/dev/rendering.md` "The death scene"), no burning, behind it the world as the player left
it, still.

- a heading by the row's `outcome`: "Victory" or "Your road ends" (UI lines);
- the row's `title` (**Over Beorggeat**, **The ring in exile**, **The road home**);
- the epilogue (§7), its paragraphs as the story screen sets them;
- the row's `coda`, if any (the duke-slain victory's: "What the last duke broke stays broken.
  Someone else will have to mend it.");
- the epitaph's facts in the death screen's form: name, race, class, level, age, the date.

Enter or Esc leaves for the main menu. A text snapshot case (`ending-screen`).

**The record**: the graveyard file stays the one record (`graveyard.toml`, `docs/dev/saves.md`
"The graveyard"). An ending appends a **`[[departed]]`** table with the `[[fallen]]` fields that
apply (name, race, gender, class, level, xp, place, turn, age, when, version) and `ending` (the
row's id). `graveyard::parse` splits on both headers; an older reader folds the `[[departed]]`
lines into the `[[fallen]]` chunk before them and ignores them (checked in the design review), so
a newer file still reads there. The record is written for every ending, victory or loss: a loss
is read by the mausoleum (§5.6), a victory by #2678's gallery. The Graveyard screen lists the
departed **with a loss's `outcome`** among the fallen (experience first), each with the row's
`record` line ("Left the Ascmearc over Beorggeat without the ring."); winners are not listed
there (#2678 decides where). **No departed character is buried**, and none is a petrified
statue of `name_statues` (`docs/dev/mapgen.md`).

### 5.6 The mausoleum: the statues of those who went home

The owner: those who left without the ring stand in the graveyard's mausoleum **as statues, not
graves**, and their epitaphs may mock their cowardice. Līctūn has no mausoleum yet; the content
slice draws one on the churchyard level (`assets/campaigns/ascmearc/levels/lictun.toml`): a
roofed stone house by the chapel, its door open, about 20 plinths, its legend's `note` saying
whose it is ("Those who came for the ring and went home without it. The town keeps them here,
where it can look at them.").

**The mechanism is the burial's** (`docs/dev/graves.md`), one kind of place more:

- A new burial terrain pair in `assets/data/terrain/`: **`empty_plinth`** (`burial =
  "departed_statue"`), with a new field **`holds = "departed"`** on the pair (the existing pairs'
  default is `fallen`). The two are the same in every rule, as every pair is (not walkable,
  transparent, stone; not the petrified `statue` fixture: no `Statue`, nothing held, not kicked
  to rubble). A filled plinth is drawn as a statue.
- `World::set_graveyard` takes the departed beside the fallen (`world::Departed`: name, race,
  class, the ending's id); the app gives it the `[[departed]]` entries whose row's `outcome` is
  `loss`, most recent first, as it gives the fallen. Kept in `WorldState::graveyard`, out of the
  state hash as the fallen are.
- `bury` fills the `departed` places as it fills the graves: in row order, **oldest first**, down
  the chain; those past the last plinth are not shown (as the dead past the deepest crypt). A
  departed place never opens a way down: only the fallen do that. No draw.
- The level's `[burial]` gains **`departed_epitaphs`**, a list of lines with `{name}` (and
  `{ending}`, the row's `record` with a lower-case first letter, optional); the n-th departed
  (oldest first, counted over the chain) takes line n modulo the list's length. Each a line of
  data, `level:<id>.burial.departed_epitaphs.<n>`, so a save's statues read in any language.
  `perception/truth.rs::epitaph` reads a filled plinth as it reads a grave. Load checks: a
  `departed` place needs `departed_epitaphs`; each line has `{name}`.

Example lines, in Līctūn's register (the town's dry Middle English plainness; the Finnish as the
crypts' epitaphs, `{name:bare}`):

| en | fi |
|---|---|
| Here stands {name}, firm as stone at last, which they were not on Beorggeat. | Tässä seisoo {name:bare}, vihdoin luja kuin kivi, mitä hän ei Beorggeatilla ollut. |
| {name}, who came for the duke's ring and went home without it. The road was long; the heart was short. | {name:bare}, joka tuli herttuan sormuksen perään ja palasi kotiin ilman sitä. Tie oli pitkä, rohkeus lyhyt. |
| Raised by the town: {name} feared the dead duke more than the living shame. Now they have both. | Kaupungin pystyttämä: {name:bare} pelkäsi kuollutta herttuaa enemmän kuin elävää häpeää. Nyt hänellä on molemmat. |

The lines themselves are the content PR's, reviewed under #378.

**Tests** (`world/campaigns/lictun_tests.rs`): the departed stand oldest first on the plinths, the
fallen and the petrified never there and the departed never in a grave; a victory's record is
never a statue; the epitaphs cycle; the hash under any departed; a save.

## 6. Endings as data

### 6.1 The rows

`assets/campaigns/ascmearc/data/endings/beorggeat.toml`, read by `content/ending.rs` through
`ContentFiles::table("endings")` (`EndingDef`; the field reference in
`assets/data/endings.toml`, which holds no entry, as `quests.toml`). One file a place; each row a
way to leave there:

```toml
[[ending]]
id = "the_road_home"
rank = 0
outcome = "loss"
level = "ascmearc"             # where: a level of the campaign
at = "Beorggeat"               # a named place on it (a legend's `name`, as `waits.at`)
title = "The road home"
ask = "Leave the Ascmearc over Beorggeat without the ducal ring? Your errand fails, and your road in the march ends here."
record = "Left the Ascmearc over Beorggeat without the ring."

[[ending]]
id = "the_ring_in_exile"
rank = 1
outcome = "victory"
level = "ascmearc"
at = "Beorggeat"
carries = "unique:ducal_ring"  # in the pack or worn
lives = ["last_duke"]          # unique creatures not yet slain
title = "The ring in exile"
ask = "Leave the Ascmearc over Beorggeat with the ducal ring, while the last duke still keeps his hall? Your road in the march ends here."
record = "Left the Ascmearc with the ducal ring, the last duke still behind it."

[[ending]]
id = "over_beorggeat"
rank = 2
outcome = "victory"
level = "ascmearc"
at = "Beorggeat"
carries = "unique:ducal_ring"
slain = ["last_duke"]          # unique creatures slain, at any hand
title = "Over Beorggeat"
ask = "Leave the Ascmearc over Beorggeat with the ducal ring? Your road in the march ends here."
coda = "What the last duke broke stays broken. Someone else will have to mend it."
record = "Left the Ascmearc over Beorggeat with the ducal ring."
```

The conditions are three kinds, all read from what the run already keeps: `carries` (the
player's pack and equipment), `slain` and `lives` (`Quests::slain`, the unique creature types
that have died at any hand). A row with none is always met. The two ring rows exclude each
other, so their ranks only order them for the wiki: the exile below the duke slain, as the owner
decided, though it is the rarer.

The errand's log entry (§3.3) is the campaign's one `[errand]` table, in
`data/endings/errand.toml`: `carries`, `objective`, `where`, `seeking`, `bearing`.
Its texts are lines of data scoped by campaign, `errand:<campaign>.<field>` (V4, #2714; not
`ending:errand.<field>`, which would collide once two campaigns have an errand), so V5's Finnish
goes in `assets/lang/fi/data/errand.toml` under `[ascmearc]`, not in `ending.toml`.

The English lives in the files as other data's does; the Finnish in
`assets/lang/fi/data/ending.toml` with its `of` hashes (`docs/dev/localization.md`), each a
line of data `ending:<id>.<field>`. **Load checks**: the level exists and holds exactly one
place of that name; `carries` names an existing unique; `slain` and `lives` name unique
creatures; ids are unique; at every place the lowest-ranked row has no condition (so `<` there
always ends the run, never strands it); every text is there in English. No Rust names an ending.

### 6.2 Which one is offered

`World::ending_here()` (one function, read by the perception and by `Action::Depart`): the rows
of the run's campaign whose place is the player's cell and whose conditions all hold, the
highest `rank` first. The dialog, the epilogue, and the screen are that row's.

### 6.3 Later endings

The seals (#2642 §5.5: marks of the run, `WorldState::seals_struck`) and whatever else the owner
decides the duke broke are later rows with a higher `rank`, each bringing the condition kind it
needs when it is added, never before (`struck = [...]`, `done = [...]` quests). A row's place
can be anywhere: the duke's hall, a seal's chamber. The rule every later row keeps: no row needs
an NPC.

## 7. The epilogue

### 7.1 The same machinery as the opening story

The opening story (`docs/dev/background.md`) is chapters of lines in data, each line with a
`when` (race, class, gender, alignment band, talents, skills, tags set by earlier lines, the
campaign, ...), a weight, and slot words (`{name}`, `{they}`, `{home}`, `{guardian}`,
`{trade}`); `background::tell(content, seed, &witness)` draws one fitting line a chapter from its
own stream and returns `Told { chapter, line }` ids, retold in the language shown
(`background::lines`, lines of data `story:<scope>.<chapter>.<line>`).

The epilogue is that, told a second time at the end:

- **Files**: `assets/campaigns/<id>/data/epilogue/NN-<chapter>.toml` (and shared ones in
  `assets/data/epilogue/` if a later campaign wants them), the background's chapter format, read
  through `ContentFiles::table("epilogue")` by the same parser in `content/background.rs`, kept
  as a second chapter list (`Background::epilogue_for(campaign)` beside `chapters_for`).
- **Lines** are as the opening story's, but **no `effects` and no `tier`** (the run is over;
  the loader refuses them in an epilogue chapter); weights only.
- **Told** by `background::tell` over the epilogue's chapters, from `Rng::epilogue(seed, spec,
  chapter)` (`epilogue/<race>,<gender>,<class>/<chapter>`), when `Action::Depart` ends the run;
  saved on `World::ending` as `told`, so the dump and the replay see it.
- **Its words and tags start from the opening story**: the opening story's slot words
  (`{home}`, `{guardian}`, `{trade}`) and the tags its lines set (`orphan`, `foretold`,
  `pretender`, ...) are recomputed from its saved `Told` ids and carried in, so an epilogue line
  can answer a beginning.
- **Lines of data** `epilogue:<scope>.<chapter>.<line>`, Finnish in
  `assets/lang/fi/data/epilogue.toml`, as `story.toml` is.

### 7.2 What a line may ask

The opening story's `When` keys, read now at the end (the age, the alignment band, the talents,
and the skills are the character's as the run ends), and four new ones, refused at load in an
opening chapter:

| Key | Reads |
|---|---|
| `ending = ["..."]` | the ending row's id (any of them); a chapter's `when` may name it too, so a whole chapter is told only for some endings |
| `outcome = "victory"` or `"loss"` | the row's outcome |
| `slain = ["..."]` | unique creatures slain, at any hand (`Quests::slain`, every one) |
| `faith = ["..."]` | the faith the character follows as the run ends (`Actor::faith`, any of them) |

The `Witness` gains `deeds: Option<Deeds>` (`None` while the opening story is told): the ending's
row, its outcome, the slain set, and the faith. Nothing else is tracked for it. A later key
(quests done, seals struck) is added with the first line that needs it.

### 7.3 The Ascmearc's chapters, with example lines

Three chapters; every chapter keeps a plain line for each outcome, so it always tells something.
The implementers write the pools (the owner reviews the texts). The examples below set the tone;
the writing rules are the opening story's (second person, past tense, plain words, no digit or
stat name, grim allowed, cruel never).

**1. `crossing`** (paragraph 1): how the character went over, one line set per ending.

| `when` | English | Finnish |
|---|---|---|
| `ending = ["the_road_home"]` | You went up over Beorggeat with nothing of the duke's, and the march closed behind you like a door. | Nousit Beorggeatin yli ilman mitään herttuan omaa, ja rajamaa sulkeutui takanasi kuin ovi. |
| `ending = ["the_ring_in_exile"]` | You went over Beorggeat by night with the ring under your shirt, and far behind you, in a dark hall in the south-east, something knew it. | Ylitit Beorggeatin yöllä sormus paidan alla, ja kaukana takanasi, pimeässä salissa kaakossa, jokin tiesi sen. |
| `ending = ["over_beorggeat"]` | You crossed Beorggeat with the ring of a dead line, and its last lord dead at last behind you. | Ylitit Beorggeatin kuolleen suvun sormus mukanasi, ja sen viimeinen herra takanasi viimein kuolleena. |

**2. `after`** (paragraph 2): what became of them, by the ending and who they are.

| `when` | English | Finnish |
|---|---|---|
| `ending = ["over_beorggeat"]`, `band = { min = "good" }` | The towns beyond the mountains heard what you had done, and in time their council sent the ring back to you with a crown. You were the first duke of Ascmearc in living memory, and you meant to be a better one. | Vuorten takaiset kaupungit kuulivat, mitä olit tehnyt, ja aikanaan niiden neuvosto lähetti sormuksen takaisin sinulle kruunun kera. Olit Ascmearcin ensimmäinen herttua miesmuistiin, ja aioit olla parempi. |
| `ending = ["over_beorggeat"]`, `class = ["thief"]` | You sold the ring to the one who had paid for it, then stole it back, because a duchy is worth more than a purse. | Myit sormuksen sille, joka oli maksanut siitä, ja varastit sen sitten takaisin, koska herttuakunta on arvokkaampi kuin kukkaro. |
| `ending = ["the_ring_in_exile"]` | The duke's servants found your trail before the spring. You have not slept two nights under one roof since, and you never will; but the ring is yours, and so is the road. | Herttuan palvelijat löysivät jälkesi ennen kevättä. Et ole sen jälkeen nukkunut kahta yötä saman katon alla etkä koskaan tule nukkumaan; mutta sormus on sinun, ja niin on tiekin. |
| `outcome = "loss"` | You told the lowland towns you had been in the Ascmearc. Few believed you, and you did not much care: you had lived, which is more than many who went there can say. | Kerroit alankojen kaupungeissa käyneesi Ascmearcissa. Harva uskoi sinua, etkä paljon välittänyt: olit jäänyt henkiin, mikä on enemmän kuin moni sinne mennyt voi sanoa. |

**3. `remembered`** (paragraph 3): one deed or one thread from the beginning, or nothing (a
chapter where no line fits tells nothing; its plain line is a short one).

| `when` | English | Finnish |
|---|---|---|
| `slain = ["attorcoppe"]` | The singers beyond the mountains made a song of Āttorcoppe's end. They got it wrong, and you let them. | Vuorten takaiset laulajat tekivät laulun Āttorcoppen lopusta. He lauloivat sen väärin, ja sinä annoit heidän laulaa. |
| `faith = ["mynster"]` | At the first house of the Mynster you came to, you gave a tenth of all you had carried out, as Sister Hild would have wanted. | Ensimmäiselle Mynsterin talolle, johon tulit, annoit kymmenyksen kaikesta mukanasi tuomasta, niin kuin sisar Hild olisi tahtonut. |
| `tags = ["foretold"]` | You found the old woman's fire again at the top of the pass, cold now, and left the last of your bread beside it. | Löysit vanhan naisen nuotiopaikan taas solan huipulta, nyt kylmänä, ja jätit viimeisen leipäsi sen viereen. |
| `tags = ["pretender"]`, `ending = ["over_beorggeat"]` | The one you had served put on the ring and called themselves duke. Some days you were sorry. | Se, jota olit palvellut, pani sormuksen sormeensa ja kutsui itseään herttuaksi. Joinakin päivinä kadutti. |

### 7.4 Tests and the wiki

`background_tests.rs` gains: an epilogue chapter refuses `effects`, `tier`, and an unknown
`ending`/`slain`/`faith` id; an opening chapter refuses the four new keys; the epilogue's tags
start from the opening story's; a pinned sample per outcome (as `the_samples_read_as_written`).
The wiki's background tables (`xtask/src/wiki/background.rs`) gain `epilogue-<chapter>.md` from
the same functions.

## 8. The last duke

### 8.1 The creature

A campaign creature, `assets/campaigns/ascmearc/data/creatures/last_duke.toml`: name "the last
duke" (his own name, if any, is the owner's to give), `unique = true`, in no population: only
the duke's hall vault places him. Faction `undead`, tags `undead` and `sapient`, alignment
`evil`, **`immune = ["poison", "stiffening"]`** (a creature's `immune` takes status ids as well
as damage types, `assets/data/creatures/README.toml` "Immunities and death"; the undead's
poison, and the owner's petrification). His level and numbers are set for the hall's danger 40
(#2642: danger 26 at the gate, 2 a floor, 40 on the eighth) beside the game's other bosses of
that band; the content PR writes them and the wiki's creature tables state them. His gear: the
ring (§4.2), carried; his arms and armour as a duke's, rolled as gear is. A lord's words as he
fights, through the `mutter` lines a creature's `[[dialogue]]` already gives, if the content
wants them; a guard of his dead household placed with him in the hall vault. No new creature
rule.

**Bound to his castle**, in data: **`budge = "never"`**. The stair-follower rule leaves out a
type whose `budge` is other than `always`, and a layer boss (`world/levels/stair_followers.rs`,
its module docs), so he never follows the player off his floor. If #2642 makes him the castle's
layer boss instead, its rule (`world/levels/layer_boss.rs`: keeps to its lair) does the same.

### 8.2 The castle on the map

Checked on the map in the design review: the Grægsæ region is `[97, 45, 119, 59]`; the corner is
solid lake; the land nearest is about (99, 51) on the east shore and (89, 58) on the south.
Taken: the castle on **an island near (113, 56)**, reached by a causeway of about **14 `road`
cells from (99, 51)**. It fits #2642 §7.5: a road cell with lake to its north and south gets
water bands there and a way port at each end; the causeway stays inside a region, so the
overworld test passes; the island is more than six cells from Steorratorr (103, 40). The
castle's cell is a location under #2642 §7.5 with a road port toward it, a new legend character
`K` (`terrain` a new `castle` overworld terrain, or `dungeon_entrance` until one is drawn, `to`
the castle's first floor, a `name`, a `note`: "The seat of the dukes of Ascmearc. No banner has
flown on it in living memory."). The alternative, Micelfenn's south shore at about (89, 58), is
south rather than south-east; the owner settled on the island.

The castle's name is the content PR's, in the place-name register (spec 02 "Names and
language"), reviewed under #378; a working name: **Heretogaburg**.

## 9. The march talks: the snow lines rewritten, and his presence

### 9.1 The snow lines

Every player line that says the pass is shut is rewritten so it can be crossed; the lines about
snow on it stay, since snow lies there and the player crossed with it at their heels. English
paths under `assets/campaigns/ascmearc/`, Finnish under `assets/lang/fi/`; each rewritten line's
`of` hash restamped (`cargo xtask lang --stamp fi`).

| Where (en / fi) | Now | Rewritten (en) | Rewritten (fi) |
|---|---|---|---|
| Beorggeat's note: `levels/ascmearc.toml:131` / `data/level.toml:29` | "The way you came; snow has closed it behind you." | "The way you came, and the way out. Snow lies on it, but it can be crossed." | "Tie, jota tulit, ja tie pois. Sillä on lunta, mutta sen yli pääsee." |
| Godgifu's `pass` topic: `data/dialogue/ceaptun.toml:209` / `dialogue/ceaptun.toml:146` | "...It closes with the first snow and doesn't open till the thaw, and this year the snow came early. You're one of us now, for the winter at least. Welcome." | "Beorggeat, the mountain gate. You came down it, I expect, like everyone. There's snow on it most of the year, but a body can get over if they've a mind to. Not many go back, mind. Whatever brought them here keeps them here. Welcome." | "Beorggeat, vuoriportti. Sä tulit sitä alas, veikkaan, niinku kaikki. Siel on lunta melkein ympäri vuoden, mut yli pääsee, jos on asiaa. Harva menee takas, kyllä. Mikä niit tänne toi, se niit myös täällä pitää. Tervetuloa." |
| The reeve's line: `data/dialogue/ceaptun.toml:225` / `dialogue/ceaptun.toml:158` | "The pass is shut till spring. Whoever's here, stays here." | "The pass is open to any who would leave. Few do, with their business unfinished." | "Sola on auki jokaiselle, joka haluaa lähteä. Harva lähtee, kun asiat ovat kesken." |
| The reeve's `trade` topic: `data/dialogue/ceaptun.toml:267` / `dialogue/ceaptun.toml:185` | "...With the pass shut and the mines dead, there's just the river..." | the same, with "With the pass under snow half the year and the mines dead, there's mostly the river." | the same, with "Nyt kun sola on puoli vuotta lumen alla ja kaivokset kuolleet, jäljellä on lähinnä joki." |
| The road's townsfolk: `data/dialogue/road.toml:21` / `dialogue/road.toml:18` | "Snow on the pass. Nobody comin' in, nobody goin' out. Bad for trade." | "Snow on the pass. 'Ardly nobody comin' in, an' them as do don't go out. Bad for trade." | "Lunta solas. Tuskin kukaan tulee sisään, ja jotka tulee, ei lähde. Huono bisnekselle." |
| The campaign's `description`: `campaign.toml:8` (a developer build's heading; no Finnish line today) | "Through Beorggeat into the Ascmearc, where the ash falls and no road leads home." | "Through Beorggeat into the Ascmearc, where the ash falls and the last duke keeps his ring." | none (as today) |

Kept, true as they stand: Cēaptūn's townsfolk "Snow on Beorggeat already. Early, this year,
ain't it." (`ceaptun.toml:22` / fi `:18`) and "Came down through the pass, did yer? Nobody goes
back that way." (`:21`, a choice, not a wall); the road chapter's "the last cart before the
snow", "the snow a day behind you", "The snow caught you on the high road"
(`data/background/08-road.toml:12, 18, 32` / fi `data/story.toml:170, 171, 173`); the partners'
"the pass is open" (`partners.toml:14, 82, 99`), now simply true. Comments that say the way back
is closed (`scenarios/ascmearc.toml:2`, `levels/ascmearc.toml:5`) are corrected with them.

### 9.2 His presence

Data only, in existing fields, a few lines each, en and fi:

- **The castle on the map** with its name and note (§8.2), seen from the start.
- **Godgifu's rumours** (`data/dialogue/ceaptun.toml`): a topic "The duke's seat" with a `route`
  to the castle's cell.
- **Reeve Leofric**: a topic "The duke": no duke in his grandfather's time or before; the reeve
  keeps the peace "in no one's name, which is a hard thing to do"; he does not go near the seat.
- **The townsfolk**: one `mutter` on the pretenders ("Some lad in Holtwīc says 'is great-gran was
  the duke's by-blow. Says it after 'is third ale.").
- **The story's `errand` lines** (§3.1).

No quest leads to the castle; no NPC is needed to find it or to leave.

## 10. The wiki

The game stays vague; the wiki states it exactly.

- **`wiki/src/ascmearc.md`**: its opening lines ("Snow closes the pass behind you. There is no
  way back") rewritten: the pass can be crossed, and crossing it ends the run. A section "Leaving
  the march", plain words first: you came for the ring; the last duke keeps it in the top hall of
  his castle in the south-east; press `<` on Beorggeat to leave; with the ring it is a victory
  (two kinds, by whether the duke still lives), without it the run ends as a loss and the
  character lives on; a thief who lifts the ring off him wins too; what leaving tells
  afterwards (the epilogue, linked to the background page). Other endings are to come.
- **A generated table of endings** (`xtask/src/wiki/ending.rs` → `endings.md`, included in
  `ascmearc.md`): each row's name, outcome, place, and what it needs, from `data/endings/`.
- **The ring**: its affixes, resistance, and ward in the uniques' generated table (`uniques.md`);
  that it is a quest object, protected as every quest object is, and that a forgotten floor's
  losses go to Hild's temple, linked to the quest-object and #2667 sections, not restated.
- **The castle and the duke**: the dungeons' and creature tables (`dungeons.md`,
  `creature-numbers-dead.md`, his row anchored; his immunities stated).
- **The epilogue**: `wiki/src/background.md` gains a section and the `epilogue-<chapter>.md`
  tables (§7.4).
- **`first-run.md`**, **`introduction.md`**: one sentence each that the run has a goal and an
  end; `wiki/TERMS.md` gains "the ducal ring", "ending", "victory", "epilogue". Where the wiki
  describes the Graveyard screen and Līctūn, it adds that those who left without the ring are
  listed there and stand in the mausoleum as statues (never buried), and that winners are not
  (#2678).

## 11. Homes of the facts, and the slices

Spec lines (rules only, no code names): **01** (a run ends by death or by leaving; the first
victory; no softlock because leaving is always open), **02** "The Ascmearc" (line 24, "The way
back is closed", becomes: Beorggeat can be crossed, and crossing ends the run; the castle),
**06** "Saves, permadeath, the graveyard" (an ending ends the run as death does; the departed are
recorded, never buried; who left without the ring stands in the mausoleum), **09** "Quests" (the errand is no quest). Topics:
`docs/dev/campaign.md` (the ending rows, the castle, Beorggeat), `background.md` (the epilogue),
`quests.md` (the errand's log entry), `saves.md` (`World::ending`, `[[departed]]`), `graves.md`
(the `departed` places, `departed_epitaphs`),
`screens.md` (the dialog, the end screen), `cli.md` (`depart`, the dump's `errand` kind and the
epilogue in the `story` layer).

Slices, each one PR, each verified as CLAUDE.md asks; the first four use showcase content only,
so a player in the Ascmearc sees nothing until V5:

1. **V1 Endings in core**: `content/ending.rs` (rows, `carries`/`slain`/`lives`, the load
   checks), `World::ending`, `World::run_over()` and every seam of §5.4 moved onto it (core's and
   the client's: each a one-word change), `ending_here`, `Action::Depart` (`depart`),
   `PerceptionView::departure`, the dump, a showcase row and a replay that ends on it.
2. **V2 The end in the client**: the dialog, `screens::on_ending`, the end screen, the save
   deleted, `[[departed]]` and the Graveyard screen, the snapshots.
   **V2b The mausoleum** (after V2): the `departed` burial places, `departed_epitaphs`,
   `World::set_graveyard` taking the losses, the tests of §5.6, a showcase plinth; Līctūn's
   mausoleum and its epitaphs (en and fi) come with V5.
3. **V3 The epilogue**: the epilogue chapters on the background's parser and `tell`, the four
   `when` keys and `Witness::deeds`, the opening story's words and tags carried in,
   `Rng::epilogue`, told on `Depart` and shown on the end screen, the wiki table functions, a
   showcase chapter. After V1 (V2 for the screen part).
4. **V4 The errand's log entry**: `QuestKind::Errand` from the `[errand]` table, the `quests`
   layer's kind, a showcase errand. After V1.
5. **V5 The duke and his ring** (content; **needs #2642** merged: its castle kind and branch,
   §7.5's locations and causeway; and V1, V2, V2b, V4): the castle and causeway, the duke, the ring
   and its tests (§4.4), the three Beorggeat rows and the errand table, the arrival's sentence,
   **the snow lines of §9.1** (the pass opens in the same release that lets it be crossed), en
   and fi, Līctūn's mausoleum and its epitaphs (§5.6), the wiki of §10 but the epilogue's, and
   a replay that takes the ring off a placed duke (`wish` and `travel`) and departs. This makes the victories playable.
6. **V6 The march talks** (content, after V3 and V5): the `errand` story chapter (§3.1), the
   Ascmearc's epilogue chapters (§7.3), the topics and lines of §9.2, en and fi.

## 12. Open questions

None. The owner answered the last three on 2026-12-03 (§1): the exile ranks below the duke slain;
the castle stands on the island near (113, 56) with the causeway; who left without the ring stands
in the mausoleum as a statue (§5.6), and winners are #2678's.
