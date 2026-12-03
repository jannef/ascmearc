# Ascmearc — The first victory: the ducal ring, carried out over Beorggeat

Design document (2026-12-03) for #2645, **pending the owner's approval** (merging this PR
approves it). Written against `origin/main` at 908255a3d. Nothing here is built; §10 cuts it
into slices. The castle's floors are the level-generators design's (#2640, draft #2642, §3.1
"The castle"); this file gives the place its story, its lord, and its ring, and none of its
floors.

## Contents

1. The owner's decisions (fixed)
2. Summary
3. The errand: how the player learns why they came
4. The ring
5. Beorggeat: leaving, and the minor victory
6. Victories as data, and the better ones to come
7. The last duke
8. His presence before the player reaches him
9. The wiki
10. Homes of the facts, and the slices
11. Open questions

## 1. The owner's decisions (fixed)

From #2645, 2026-12-03, not re-decided here:

- **The castle**: the seat of the last Duke of Ascmearc, in the **south-east corner** of the map,
  on the map from the start (no hidden entrance for now). The boss floor is about **danger 40**.
  Its floors use the castle recipe of #2642.
- **The duke**: the last of his line, where it counts; rumours of pretenders and of bastards'
  descendants. A cursed, tragic undead lord, bound to his castle and his crimes. He betrayed his
  oaths and failed to keep the sacred order of the realm; evil now leaks up from deep beneath
  the surface, where it used to be sealed. There has been no duke for a long time, which is why
  a reeve runs the region. An undead with a mind.
- **The ring**: the **ducal ring of Ascmearc**, a trophy he carries. Finding it is the initial
  quest, the reason the player comes to Ascmearc.
- **The first victory (minor)**: carrying the ring to **Beorggeat**, the pass the player came in
  by, closed by snow, lets the player leave and win a minor victory. Better victories come later
  and set right what the duke broke (the seals, #2640).
- Constraints: no softlock (spec 01: while the character lives the victory stays reachable; no
  lost item closes the way); the victory needs no NPC (2026-11-29); numbers in data; player text
  in `assets/lang/` (en and fi); no event buses or callbacks.
- Deferred (#196): access to the castle barred by evil mists until deeds are done or an item is
  found. This design leaves the gate open and does not build toward the mists.

## 2. Summary

| Piece | Decision | Where |
|---|---|---|
| Why the player came | the story's last paragraph, a campaign chapter `errand`, says it in the character's own way; the arrival line and the quest log say it plainly | §3 |
| The quest log | a first entry from the campaign's victory data, not a `QuestDef`: no giver, no reward, never counted as a quest | §3.3 |
| The ring | a unique (`ducal_ring`, a gold ring) the duke wears; never harmed or crafted (as every unique already); new: **`fated`**, one flag in its file, read by the four paths that could still take it out of the world | §4 |
| A forgotten floor | the only place a dropped ring could vanish; there it goes back to the duke's hall | §4.4 |
| Beorggeat | the snow lets the ring's bearer by; `<` on the pass with the ring asks the one dialog, then `depart` ends the run | §5 |
| The end | the victory screen (the death screen's frame, its own words), the save deleted as on death, the character appended to `graveyard.toml` as a `[[departed]]` entry, never buried | §5.4 to §5.6 |
| More victories | rows of `data/victories/` with a rank; the best one met is offered; the seals' victory is a later row with a condition of its own | §6 |
| The duke | a unique campaign creature, sapient, undead, wearing the ring; his hall is the castle's last floor (#2642) | §7 |
| Before him | data only: the castle's cell and note, a rumour, the reeve's topic, townsfolk lines | §8 |

## 3. The errand: how the player learns why they came

Three places tell it, from the most personal to the plainest. None needs a person in the march.

### 3.1 The story's last paragraph

The story screen opens once as a run begins (`screens::on_run_start`, `docs/dev/background.md`
"Shown"): it is the first thing a new character reads. The Ascmearc already has one chapter of
its own, `road` (`data/background/08-road.toml`, paragraph 4). Add a second, **`errand`**
(`data/background/09-errand.toml`, paragraph 4, after the road), whose lines are each a reason to
want the ring, told for who the character is, all ending at the same object:

- a plain line any character fits (the chapter must always tell something): someone beyond the
  mountains pays well for the ring of a dead duchy, and the character took the job;
- lines with a `when` by class or alignment band, for example a paladin sent to bring the
  token of a broken oath home to the order that witnessed it, a thief after the one prize in
  the march worth the climb, a scholar who read that the dukes' ring was the seal of the march;
- lines for a pretender's agent, so the rumours of §8 have someone at the table.

Effects stay off these lines (no gold, no items): the errand is the run's purpose, not a fortune
roll, and every line is a common one. The implementers write the pool (as with B3's 141 lines);
the owner reviews the texts. A run started on the scenario's own character (`--scenario` alone,
tests) tells no story; §3.3 covers it.

### 3.2 The arrival line

The scenario's `arrival` (`scenarios/ascmearc.toml`) gains a second sentence that names the
errand without the motive: *"The pass opens on the Ascmearc. Far to the east, Fyrbeorg smokes.
Somewhere in the south-east the last duke keeps his ring."* `campaign.toml`'s `description`
(the New run heading in a developer build) names the ring too.

### 3.3 The quest log's first entry

The log (`q`) lists the errand first from the first turn, while the run lasts. It is **not a
`QuestDef`**: a quest has a giver and a turn-in, and this has neither. The precedent is the
patron's commission (`QuestKind::Commission`, `docs/dev/quests.md`): a log entry that is no
quest, so nothing that tallies quests (experience, the guild's ranks, goodwill, `completed`)
sees it. Add `QuestKind::Errand` beside it (`#[serde(skip_deserializing)]`, never in a quest
file), filled by `PerceptionView::quests` from the victory rows that are **known** (§6), listed
before the active quests.

Its words come from the victory's row, two breadcrumbs by whether the player carries the ring
(the pack or worn; the player's own pack is theirs to know, so this leaks nothing):

| | Objective | Status |
|---|---|---|
| Not carried | "Find the ducal ring of Ascmearc, which the last duke wears, and carry it out over Beorggeat." | "You have not found the ring." |
| Carried | the same | "You carry the ring. Beorggeat will let its bearer pass." |

With its `where`: "The duke's seat stands in the south-east of the march." The `quests` dump
layer lists it (kind `errand`), so a dump of a fresh Ascmearc run shows it.

## 4. The ring

### 4.1 The item

A campaign unique, `assets/campaigns/ascmearc/data/uniques/ducal_ring.toml`: `id = "ducal_ring"`,
`name = "the Ducal Ring of Ascmearc"`, `object = "gold_ring"`, a `lore` line. It is placed once,
by the duke's gear line, as the wanted wear theirs (`herrick.toml`'s Turncoat):
`[[creature.gear]] chance = 100, one_of = ["unique:ducal_ring"], keep = "wear"`.

What it does on a finger is the content PR's to write: a few affixes of a lord's bearing
(Presence, Willpower) at the castle's item level, written with their values as every unique is
(`docs/dev/magic-items.md` "Unique items"), and **no curse**: a cursed ring that would not come
off is not a loss, but a trophy the player must wear to win is a burden the minor victory does
not need. Its worth is its own item level's, as every unique's.

### 4.2 One flag: `fated`

Every unique is already never harmed (acid, rust, fire, ruin, a failed temper, soaked paper:
`magic::worked::protected` keys on `Stack::is_unique`), never crafted (Temper, Whittle, Set,
Salvage, Enchanting, recipes refuse it), and never sacrificed (`world/faith/sacrifice.rs` leaves
out a unique). What is left are the few ways an item leaves the world or the player's reach for
good. For those, the ring's file says **`fated = true`** (`UniqueDef::fated`, default false), and
one test, `Stack::is_fated` (through the unique's def), is read in each place below.

Considered and not taken:

- **Named `bound`**: the word is taken. `World::bound` is a cursed thing that will not come off
  (`world/items/curse.rs`, `knock_away.rs`'s "A cursed weapon (`bound`) stays"), and
  `Actor::kept` is a beast that crosses every stair. `fated` says what it is for.
- **Undroppable** (the ring never leaves the pack once taken): one gate, but it fights the
  player for nothing (giving it to an ally to wear, laying it down to swap rings, a shapechange
  that bars the ring slot drops it at their feet today) and it still needs every path that takes
  from the pack to know it. Dropping is safe on every kept level (§4.3).
- **Return to the hall on any loss**: a rule that finds "the ring is nowhere" needs a search of
  every level's piles and every actor's pack, or a tracker of where the ring is; both are more
  than the four filters it would replace. The return is kept only for the one place a whole
  level vanishes (§4.4).

### 4.3 Every way an item leaves today, and the ring

Read against the code: every caller of `Equipment::after_removal` and `outcome::remove_stacks`,
the item damage path, the shops, the forgetting of floors.

| Way | Today | The ring |
|---|---|---|
| Acid, rust, fire, heat, ruin, a failed temper or whittle, soaked paper | item damage, `item_damage.rs` | already protected (unique) |
| Lava, burning ground | harm through item damage; the pile stays | already protected; it lies there |
| Deep water, broken ice | the pile stays on the bottom; wading fishes it out (`ice.rs`) | nothing new |
| Temper, Whittle, Set, Salvage, Cut, Enchanting, recipes | refused for a unique | nothing new |
| Sacrifice at an altar | a unique is never taken | nothing new |
| Quest hand-in | only what a quest asks for | **load check**: no quest's `bring` or `deliver` names a fated unique |
| A creature's theft (`world/creatures/snatch.rs`) | one loose stack into the thief's pack, dropped where it dies | **`fated` skipped** in the pick: a thief could blink off into a level the player never finds again |
| The tithe outcome (`outcome.rs::tithe`, the dead altar, divine wrath) | the most valuable stack vanishes | **`fated` skipped** in the choice (the next most valuable goes) |
| Selling, and lying on a shop floor | `Shops::trades` makes a stack goods; a restock may take goods away | **`fated` is never goods**, like the currency: no keeper buys it, and dropped on a shop floor it is the player's and free to pick up |
| Dropping, throwing | lies on the cell; every level the run made is kept | nothing new |
| An ally wearing it (`give`, equipping an ally) dies or is left | its pack falls where it dies | nothing new on a kept level; §4.4 on a forgotten one |
| A forgotten floor (Grundlēas, a Pit's floors: `endless.rs::forget_floor`) | its piles and the actors left on it go | **the return** (§4.4) |
| Decurse, a shape that bars the slot (`body_slots.rs`) | falls at the player's feet | nothing new |
| Eating, drinking, reading, Devour | only food, potions, scrolls, corpses | never a ring |
| Polymorph or transmutation of an item | no such rule exists | when one is added, it reads `is_fated` (§10's note for spec 01) |
| The duke's end, by any death | `fight.rs::dies`: his pack falls where he dies | a test kills him every way the game kills (§4.5) |
| The player steals or pilfers it from the duke (`steal.rs`, `pilfer.rs`) | Steal takes nothing worn; Snaffle's blow takes a stack of his carry | allowed: a thief's way to the victory is a way, not a loss |

### 4.4 The return

The one wholesale loss is a forgotten floor. In `World::forget_floor`, before the level state
goes: each fated stack in its piles or in the pack of an actor left on it is moved to its
**home**, a place the unique's file names, `home = { level, at }` (a level of the campaign and a
named place on it, checked at load exactly as `waits` is for an escort: one place of a hand-made
level, or of a vault the branch pins on that floor). For the ring, the duke's hall (#2642's named
vault on the castle's last floor). Nothing is said: the player was not there. The wiki states it
(§9). One line in `forget_floor`, a helper beside it; no event, no hook.

A dungeon that forgets is the only kind; if a later feature removes levels or actors another
way, it calls the same helper. The load check that a fated unique has a `home` keeps the
question from being forgotten.

### 4.5 Tests

`world/campaigns/ducal_ring_tests.rs`: the four filters (a thief beside a player with only the
ring takes nothing; the tithe takes the next stack; a keeper offers nothing for it and a restock
leaves it on the floor; a quest naming it is refused at load); a ring dropped on a Grundlēas
floor and the floor left lies in the hall; the duke killed by a blow, a spell, a trap, petrified,
and in a cursed room drops it on his floor; every Ascmearc unique with `fated` has a `home`.

## 5. Beorggeat: leaving, and the minor victory

### 5.1 Why the snow lets the bearer by (proposal)

Today the pass "closes with the first snow and doesn't open till the thaw" (Godgifu), and
"nobody goes back that way". Proposed: since the duke broke his oaths, **the snow on Beorggeat
does not thaw**: the march is shut, the way the evil under it was once shut in. The dukes kept
the gate by their ring, the seal of the march, and the snow still knows it. So the pass opens to
the ring's bearer and to no one else, and nothing on the map changes: Beorggeat stays one cell
of `mountain_pass`. The townsfolk's lines about the thaw get one more beside them ("It's never
thawed, not since...") in §8. This is open question 1.

### 5.2 What the player does

- **Stepping onto the pass** while carrying the ring says, once a visit, the victory row's
  `arrive` line: "The wind drops on Beorggeat. The snow lies still before the ring." (one call
  in `travel.rs::player_moves`, beside the reach quests' mark).
- **`<` on the pass** (`Action::Ascend`: up and over, the way the player came down; there are
  no stairs on the cell, so today it is refused):
  - with the ring, the client asks the dialog (§5.3); confirmed, it sends **`Action::Depart`**
    (replay text `depart`, priced as `Stairs`), and core checks the condition again;
  - without it, core refuses with no time and the row's `closed` line: "Snow has shut
    Beorggeat. Nothing crosses it."
- The client knows whether to ask from the perception: `PerceptionView::departure`, the victory
  row offered here (§6.2) or none, computed by core from the player's cell and pack. The client
  names no victory and reads no ground truth.

`Action::Depart` with no victory offered is refused with no time, so a replay or the CLI cannot
win by sending it anywhere.

### 5.3 The dialog

The one parameterized dialog (`ui/dialog_screen.rs`, `Dialog::yes_no`), its words from the row:

- title: **Beorggeat**
- text: "Leave the Ascmearc over Beorggeat, carrying the ducal ring? Your road ends here."
- options: **Leave the Ascmearc** (`y`) and **Stay** (`n`, Esc; the safe option, selected
  first). Not `required`.

A text snapshot case in `ui/screen_snapshots.rs` (`depart-dialog`).

### 5.4 What ends

`Action::Depart` sets **`World::victory`** (`Option<Victory>`, saved, beside `World::death` and
shaped like `Death`: the turn, the time, the place, and the row's id). The turn ends there; no
creature acts after it. `screens::on_victory` (beside `on_death`, before `on_level_up`) opens the
victory screen, and, as on death, deletes the character's save, summary, and snapshot
(`SaveStore::delete_character`); `save_run` never writes a run with a victory. The run is over:
there is no "keep playing". A replay ends on it as on a death, and `replay --verify` checks it.

### 5.5 The end screen

The death screen's frame (frosted panel; `docs/dev/rendering.md` "The death scene"), its own
words, and no burning: behind it the world as it stood when the player left, still. Its lines:

- the row's `ending` title: **Over Beorggeat**;
- the row's `ending` text, two or three short paragraphs: the climb, the march below with the
  ash still falling on it, and the line that marks the victory as the lesser one without saying
  so: "What the last duke broke stays broken. Someone else will have to mend it.";
- the epitaph's facts in the death screen's form: name, race, class, level, age, the date;
- "Remembered among those who left the Ascmearc." when the record went in (§5.6).

Enter or Esc leaves for the main menu, as the death screen does. A text snapshot case
(`victory-screen`). Whether the night of the title should come up behind it, as it does at a
death, is a look for later (the FX team), not this design.

### 5.6 The run's record

The graveyard file stays the one record (`graveyard.toml`, `docs/dev/saves.md` "The
graveyard"), the one file read leniently across versions. A victory appends a **`[[departed]]`**
table with the `[[fallen]]` fields that apply (name, race, gender, class, level, xp, place, turn,
age, when, version) and `victory` (the row's id). `graveyard::parse` splits on both headers; an
older reader folds the `[[departed]]` lines into the `[[fallen]]` chunk before them and ignores
them, so a newer file still reads there.

- The Graveyard screen lists the departed with the fallen, in the same order (experience
  first), their line in the row's words: "Left the Ascmearc over Beorggeat with the ducal ring."
- `World::set_graveyard` and the statues take the fallen only: **no departed character is laid
  in Līctūn**.

## 6. Victories as data, and the better ones to come

### 6.1 The row

`assets/campaigns/ascmearc/data/victories/beorggeat.toml`, one file a victory, read by
`content/victory.rs` through `ContentFiles::table("victories")` (`VictoryDef`; the field
reference in `assets/data/victories.toml`, which holds no entry, as `quests.toml`):

```toml
[[victory]]
id = "beorggeat"
rank = 1                       # the minor one; a better victory ranks higher
level = "ascmearc"             # where: a level of the campaign
at = "Beorggeat"               # a named place on it (a legend's `name`, as `waits.at`)
carries = "unique:ducal_ring"  # what the player must carry (pack or worn)
known = "start"                # in the quest log from the first turn
name = "The ducal ring"
objective = "Find the ducal ring of Ascmearc, which the last duke wears, and carry it out over Beorggeat."
where = "The duke's seat stands in the south-east of the march."
seeking = "You have not found the ring."
bearing = "You carry the ring. Beorggeat will let its bearer pass."
arrive = "The wind drops on Beorggeat. The snow lies still before the ring."
closed = "Snow has shut Beorggeat. Nothing crosses it."
ask = { title = "Beorggeat", text = "...", leave = "Leave the Ascmearc", stay = "Stay" }
ending = { title = "Over Beorggeat", text = ["...", "..."] }
record = "Left the Ascmearc over Beorggeat with the ducal ring."
```

The English lives in the file as other data's does; the Finnish in
`assets/lang/fi/data/victory.toml` with its `of` hashes (`docs/dev/localization.md`), each a line
of data `victory:<id>.<field>`. Load checks: the level exists and holds exactly one place of
that name, the `carries` unique exists and is `fated` (a victory may never hang on an item that
can be lost), the ids are unique, a campaign with any row has one `known = "start"`, and every
text is there in English. No Rust names a victory.

### 6.2 Which one is offered

`World::victory_here()` (one function, read by the perception and by `Action::Depart`): the rows
of the run's campaign whose place is the player's cell and whose conditions all hold, the
highest `rank` first. The dialog and the screen are that row's. Two rows at one place with
different conditions are two victories, the better one taken when both are met.

### 6.3 The better victories, beside it

The seals (#2642 §5.5: marks of the run, `WorldState::seals_struck`) and whatever the owner
decides the duke broke are later rows with a higher `rank` and **a condition kind of their own**,
each added with the first row that needs it, never before: `struck = ["..."]` (marks of the
run), `slain = ["..."]` (unique creatures, read from `Quests::slain`), `done = ["..."]` (quests).
`known` gains a second form then: listed once a quest or a deed reveals it (as `reveals` does a
place). The pass stays one possible place among many: a row's `level` and `at` can be the
duke's hall, a seal's chamber, anywhere.

Rules every later row keeps, checked at load where they can be: the minor victory is never
removed or made harder (it is the one that is always reachable); no row needs an NPC; a row's
conditions are deeds the world can always still allow while the character lives (a fated item,
a mark whose stone stands on a kept level, #2642 §5.5's rules 2 and 3).

## 7. The last duke

### 7.1 The creature

A campaign creature, `assets/campaigns/ascmearc/data/creatures/last_duke.toml`: name "the last
duke" (his own name, if any, is the owner's to give), `unique = true`, in no population: only
the duke's hall vault places him. Faction `undead`, tags `undead` and `sapient` (a thinking dead
lord, among the "thinking, speaking kinds" the tag already names), alignment `evil`.
His level and numbers are set for the hall's danger 40 (#2642's table: danger 26 at the gate, 2
a floor, 40 on the eighth) beside the game's other bosses of that band; the content PR writes
them and the wiki's creature tables state them. His gear lines: the ring (§4.1), worn; his arms and
armour as a duke's, rolled as gear is.

What makes him a person rather than a bag of hit points stays inside existing rules: a lord's
own words heard as he fights, through the `mutter` lines a creature's `[[dialogue]]` already
gives its type, if the content wants them; a guard of his dead household placed with him in the
hall vault. No new creature rule is asked for here.

**Bound to his castle**: he is placed only on the last floor and follows the player on stairs by
the ordinary rule only. Nothing more is needed for the ring: wherever he ends, his pack falls
there, on a kept level.

### 7.2 The castle on the map

The south-east corner of the overworld today is Grægsæ's water (rows 36 to 59, the lake reaching
the east edge). Proposed: the castle stands on **a headland or an island in Grægsæ's south-east**,
drawn into the map with a short causeway of `road` cells from the shore, a new legend character
`K` with `terrain` the castle's (a new `castle` overworld terrain, or `dungeon_entrance` until
one is drawn), `to` the castle's first floor, a `name`, and a `note` ("The seat of the dukes of
Ascmearc. No banner has flown on it in living memory."). Six cells or more from every other
place, every walkable cell in a region (the overworld test checks both). This is open question 3.

The castle's name is the content PR's, in the place-name register (spec 02 "Names and
language"), reviewed under #378; a working name: **Heretogaburg** (*heretoga*, the Old English
for a duke, and *burg*, a stronghold).

## 8. His presence before the player reaches him

Data only, in existing fields, a few lines each, all in en and fi:

- **The castle on the map** with its name and note (§7.2), seen from the start.
- **Godgifu's rumours** (`data/dialogue/ceaptun.toml`): a topic "The duke's seat" with a
  `route` to the castle's cell (a rumour marks the way; the castle is not hidden, so spec 09's
  rule holds).
- **Reeve Leofric**: a topic "The duke": there has been no duke in his grandfather's time or
  before; the reeve keeps the peace "in no one's name, which is a hard thing to do"; he does not
  go near the seat.
- **The townsfolk**: one `lines` entry on the pass ("It never thaws up there now. Not since
  the duke went bad, me nan said.") and one `mutter` on the pretenders ("Some lad in Holtwīc says
  'is great-gran was the duke's by-blow. Says it after 'is third ale.").
- **The story's `errand` lines** (§3.1), including a pretender's agent.

No quest leads to the castle; no NPC is needed to find or to leave.

## 9. The wiki

The game stays vague; the wiki states it exactly.

- **`wiki/src/ascmearc.md`**: a section "Winning: the ducal ring", plain words first: you came
  for the ring; the last duke wears it in the top hall of his castle in the south-east; carry it
  to Beorggeat and press `<` there to leave and win; this is the first and least of the march's
  endings, and others are to come. A worked example box is not needed: there are no numbers.
- **The ring's facts, exactly**: it is never damaged, crafted, sacrificed, sold, stolen by a
  creature, or taken by an altar's tithe; it may be dropped, given to an ally, or left anywhere;
  left on a floor of Grundlēas (or a Pit) that is then forgotten, it goes back to the duke's
  hall. Its affixes are in the uniques' generated table (`uniques.md`) with the others.
- **The castle**: its floors and dangers from the dungeons' generated tables (`dungeons.md`), the
  duke from the creature tables (his row anchored, `creature-numbers-dead.md`).
- **A generated table of victories** (`xtask/src/wiki/victory.rs` → `victories.md`, included in
  `ascmearc.md`): the name, where, and what you need, from `data/victories/`. One row today.
- **`first-run.md`** and **`introduction.md`**: one sentence each that the run has a goal and
  where it is told; `wiki/TERMS.md` gains "the ducal ring", "victory", and "fated" (if the word
  shows in the game; else the wiki's term is "cannot be lost") pointing at the new section.

Where the wiki describes the Graveyard screen and Līctūn's graves, it adds that the departed are
listed there and never buried.

## 10. Homes of the facts, and the slices

Spec lines each slice edits (rules only, no code names): **01** (the minor victory exists, and
"no lost item closes the way" is how the ring is kept), **02** "The Ascmearc" (Beorggeat is
closed to all but the ring's bearer; the castle; Gilde chain line unchanged), **06** "Saves,
permadeath, the graveyard" (a victory ends the run as death does; the departed are recorded,
never buried), **09** "Quests" (the errand is no quest). Topics: `docs/dev/campaign.md` (the
victory rows, the castle, Beorggeat), `quests.md` (the errand's log entry), `magic-items.md`
(`fated`, `home`), `saves.md` (`World::victory`, `[[departed]]`), `screens.md` (the dialog, the
victory screen), `cli.md` (`depart`, the dump's `errand` kind).

Slices, each one PR, each verified as CLAUDE.md asks:

1. **V1 Fated** (core, showcase content): `UniqueDef::fated` and `home`, the four filters, the
   return in `forget_floor`, the load checks, the tests of §4.5 on a showcase unique.
2. **V2 Victories** (core and client, showcase content): `content/victory.rs`, `World::victory`,
   `victory_here`, `Action::Depart`, `PerceptionView::departure`, the `QuestKind::Errand` entry,
   the dialog, the victory screen, `[[departed]]` and the Graveyard screen, the snapshots, a
   replay that wins on a showcase row.
3. **V3 The last duke** (content; needs #2642's castle kind and the castle branch): the castle
   on the overworld, the duke, the ring, the Beorggeat row, the errand chapter, the arrival, §8's
   lines, en and fi, the wiki of §9, and a replay that takes the ring off a placed duke (`wish`
   and `travel`) and departs.

V1 and V2 ship nothing a player sees in the Ascmearc; the errand appears only with V3, so no
release ever tells the player to find a ring no level places.

## 11. Open questions

Each has the default this design takes if the owner says nothing.

1. **Why the pass opens.** Default: the snow on Beorggeat has not thawed since the duke broke his
   oaths; the ring, the seal of the march the dukes kept the gate by, lets its bearer by (§5.1).
2. **The ring alone, or the duke dead too?** Default: the ring alone; a thief who lifts it off
   him and runs wins the same minor victory.
3. **Where in the south-east.** The corner is lake today. Default: a headland or island in
   Grægsæ's south-east with a causeway from the shore (§7.2).
4. **The departed in the Graveyard screen.** Default: listed with the fallen under the same
   title; the alternative is a page of their own.
