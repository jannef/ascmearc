# Ascmearc — The first victory: the ducal ring, carried out over Beorggeat

Design document (2026-12-03) for #2645, **pending the owner's approval** (merging this PR
approves it). Written against `origin/main` at 908255a3d, revised after the design review at
756396561. Nothing here is built; §10 cuts it into slices. The castle's floors are the
level-generators design's (#2640, draft #2642, §3.1 "The castle"); this file gives the place its
story, its lord, and its ring, and none of its floors.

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
| The ring | a unique (`ducal_ring`, a gold ring) the duke carries in his pack; never harmed or crafted (as every unique already); new: **`fated`**, one flag in its file, read by the few paths that could still take it out of the world | §4 |
| A forgotten floor | the only place a dropped ring could vanish; there it goes back to the duke's hall, by the same sweep #2667 builds for quest objects | §4.4 |
| Beorggeat | the snow lets the ring's bearer by; `<` on the pass with the ring asks the one dialog, then `depart` ends the run | §5 |
| The end | the victory screen (the death screen's frame, its own words), the save deleted as on death, the character appended to `graveyard.toml` as a `[[departed]]` entry, never buried | §5.4 to §5.6 |
| More victories | rows of `data/victories/` with a rank; the best one met is offered; the seals' victory is a later row with a condition of its own | §6 |
| The duke | a unique campaign creature, sapient, undead, carrying the ring, keeping to his hall (`budge = "never"`); his hall is the castle's last floor (#2642) | §7 |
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
| Not carried | "Find the ducal ring of Ascmearc, which the last duke keeps, and carry it out over Beorggeat." | "You have not found the ring." |
| Carried | the same | "You carry the ring. Beorggeat will let its bearer pass." |

With its `where`: "The duke's seat stands in the south-east of the march." The `quests` dump
layer lists it (kind `errand`), so a dump of a fresh Ascmearc run shows it.

## 4. The ring

### 4.1 The item

A campaign unique, `assets/campaigns/ascmearc/data/uniques/ducal_ring.toml`: `id = "ducal_ring"`,
`name = "the Ducal Ring of Ascmearc"`, `object = "gold_ring"`, a `lore` line. It is placed once,
by the duke's gear line, in the syntax of the wanted's (`herrick.toml`'s Turncoat):
`[[creature.gear]] chance = 100, one_of = ["unique:ducal_ring"], keep = "carry"`.

**Carried, not worn** (the owner, #2645: "a trophy he carries"). A worn ring could not be lifted:
Steal and the pilfering blows take only what is not worn (`world/skills/steal.rs::pockets`,
`!actor.equipment.holds(i)`; `world/combat/pilfer.rs` through the same `pockets`), so a worn ring
would leave killing him as the only way. Carried, it is one of his pockets, and a thief may lift
it (open question 2). The cost: the duke does not have the ring's affixes himself. Placing it is
the one placement a fated unique may have (§6.1).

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
| Quest hand-in, a reward, a trader's offer, the drop pool, another placement | quests take what `bring`/`deliver` name; rewards (`items = ["unique:..."]`), offers (`uniques = { ... }`, `world/people/wares.rs`), and the pool (`pool = true`) make a unique | **load check** (§6.1): a fated unique has exactly one placement, its home creature's gear line; no `pool`, and named by no quest, reward, offer, kit, vault, level, or other gear line. So there is never a second ring, and no hand-in takes it |
| A creature's theft (`world/creatures/snatch.rs`) | one loose stack into the thief's pack; the thief fights on where it is (no flight, no blink) and the stack falls where it dies | **`fated` skipped** in the pick. Not for a lost ring: a thief that survives on a forgotten floor is covered by §4.4. The filter is one line and keeps the ring in the player's hands rather than in a fight to win back |
| The tithe outcome (`outcome.rs::tithe`, the dead altar, divine wrath) | the most valuable stack vanishes | **`fated` skipped** in the choice (the next most valuable goes) |
| Selling, and lying on a shop floor | `Shops::trades` makes a stack goods; a restock may take goods away | **`fated` is never goods**, like the currency: no keeper buys it, and dropped on a shop floor it is the player's and free to pick up |
| Dropping, throwing | lies on the cell; every level the run made is kept | nothing new |
| An ally wearing it (`give`, equipping an ally) dies or is left | its pack falls where it dies | nothing new on a kept level; §4.4 on a forgotten one |
| Given to an escort (`world/allies/collar.rs` → `world/people/escort.rs::give_escort`, `put_on_escort`) | the escort wears it; released when its quest is done (`escort_released`), it keeps the ring as a non-ally NPC, and Steal cannot take a worn thing back | **`fated` refused** in `give_escort` (one line, with a refusal line in `assets/lang/`): the ring never walks off with an NPC |
| A summoned or risen ally's end (`fight.rs::creature_dies`'s early return; `world/allies/ally.rs::departs`) | it leaves no corpse and no pile, at death or when its time runs out | safe today only because Give lets a non-escort ally take only neck items (`fits_neck`), never a ring. A later Give that hands such an ally more **reads `is_fated`** and refuses it |
| A forgotten floor (Grundlēas, a Pit's floors: `endless.rs::forget_floor`) | its piles and the actors left on it go | **the return** (§4.4) |
| Decurse, a shape that bars the slot (`body_slots.rs`) | falls at the player's feet | nothing new |
| Eating, drinking, reading, Devour | only food, potions, scrolls, corpses | never a ring |
| Polymorph or transmutation of an item | no such rule exists | when one is added, it reads `is_fated` (§10's note for spec 01) |
| The duke's end, by any death | `fight.rs::dies`: his pack falls where he dies; stoned, it stays in his statue (`world/creatures/statue.rs::lay_statue`, `Statue::holds`), which keeps it on a kept level | a test kills him every way the game kills (§4.5) |
| The player steals or pilfers it from the duke (`steal.rs`, `pilfer.rs`) | Steal, Snaffle, and the Fambles take one of his pockets (`pockets`: coins first, else one loose stack) | allowed, and possible because he carries it (§4.1): a thief's way to the victory is a way, not a loss |

### 4.4 The return

The one wholesale loss is a forgotten floor. In `World::forget_floor`
(`world/levels/endless.rs`), before the level state goes, each fated stack held anywhere on the
floor is moved to its **home**. Anywhere means every stack store of the floor's `LevelState` and
every pack on it:

- its piles (`objects`), corpses included, since a corpse's things are ordinary pile stacks;
- its statues (`statues[].holds`): a creature killed by stoning becomes a statue that holds all
  it carried (`world/creatures/statue.rs::lay_statue`), so a stoned thief or ally takes the ring
  with it;
- its chests (`chests[].holds`): the player cannot put anything in one, but the sweep costs
  nothing and leaves no store unread;
- the pack of every actor left on it (not the retinue, which comes along).

The home is a place the unique's file names, `home = { level, at }`: a level of the campaign and a
named place on it, checked at load exactly as `waits` is for an escort (one place of a hand-made
level, or of a vault the branch pins on that floor). The stack is laid **on the place's cell or
the nearest free one**, as `world/people/escort_waits.rs` places a waiting escort. For the ring,
the duke's hall (#2642's named vault on the castle's last floor). Nothing is said: the player was
not there. The wiki states it (§9).

**One sweep, shared with #2667.** The softlock bug #2667 (forgotten floors delete quest objects,
escorts, and wanted uniques) is fixed by a general hook in `forget_floor`: one walk over the same
stores (piles, statues, chests, packs) that hands each stack to whoever claims it, a quest object
going to the parent level's stairs or the player. The fated return is one more case of that walk,
not a second walk: whichever PR lands first builds the walk, and the other adds its case to it. No
event, no hook beyond that one call.

A dungeon that forgets is the only kind; if a later feature removes levels or actors another
way, it calls the same walk. The load check that a fated unique has a `home` keeps the
question from being forgotten.

### 4.5 Tests

`world/campaigns/ducal_ring_tests.rs`: the four filters (a thief beside a player with only the
ring takes nothing; the tithe takes the next stack; a keeper offers nothing for it and a restock
leaves it on the floor; an escort refuses it); the load checks (a quest, a reward, an offer, a
second gear line, or `pool` naming a fated unique is refused; a fated unique without a `home` is
refused); the return, each from a Grundlēas floor then left: a ring dropped on it, carried by an
ally left on it, carried by a stoned carrier (its statue), each lies in the hall, on the place's
cell or the nearest free one when that is taken; the duke killed by a blow, a spell, a trap,
petrified, and in a cursed room leaves it on his floor (in his statue when petrified); the
player's Steal on the duke can lift it.

## 5. Beorggeat: leaving, and the minor victory

### 5.1 Why the snow lets the bearer by (proposal)

The game already says the pass is seasonal: it "closes with the first snow and doesn't open till
the thaw, and this year the snow came early" (Godgifu), the player came over "the last cart
before the snow" or "with the snow a day behind you" (the road chapter), and "Nobody comin' in,
nobody goin' out" (the townsfolk). This design keeps all of that true. Proposed: **this winter's
early snow will not go.** The duke's broken oaths let up what was sealed beneath the march, and
what rises from below holds the snow on Beorggeat as it holds the march shut. The dukes kept the
gate by their ring, the seal of the march, and the snow still knows it: the pass opens to the
ring's bearer and to no one else. Nothing on the map changes: Beorggeat stays one cell of
`mountain_pass`.

**The calendar.** The game keeps a 12×30-day calendar (`docs/dev/time.md`), and a long run
reaches the months a player would expect a thaw in. Nothing on the map reads the month today
(only the horoscope's element seasons do, `content/horoscope.rs`), and Beorggeat will not either:
**whatever the season, the pass stays shut to all but the ring's bearer.** A run that lasts into
summer finds the snow still lying there, which is the story's point: this is no ordinary winter.
The wiki says so plainly (§9). The lines that tell it are in §8; the existing lines kept and the
ones rewritten are listed there. This is open question 1.

### 5.2 What the player does

- **Stepping onto the pass** while carrying the ring says, once a visit, the victory row's
  `arrive` line: "The wind drops on Beorggeat. The snow lies still before the ring." (one call
  in `travel.rs::player_moves`, beside the reach quests' mark).
- **`<` on the pass** (`Action::Ascend`: up and over, the way the player came down; there are
  no stairs on the cell, so today it is refused):
  - with the ring, the client asks the dialog (§5.3); confirmed, it sends **`Action::Depart`**
    (replay text `depart`, priced as `Stairs`), and core checks the condition again;
  - without it, core refuses with no time and a `closed` line: "Snow has shut Beorggeat.
    Nothing crosses it." Which row's: of the rows whose place is the player's cell, met or not,
    the **lowest `rank`** (the one always reachable, the minor victory), so the line names what
    the player can still do. `World::closed_here()` beside `victory_here` (§6.2) returns it;
    `<` on a cell no row names is refused as today (`travel.rs::take_stairs`).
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
creature acts after it.

**`World::run_over()`** (death or victory) is the one test of "is the run still going", added in
V2, and every seam that decides it reads it instead of `death()`/`state.death`: `save.rs`'s
`save_run` (about line 204) and its second check (about 394), `ui/parting.rs` (40),
`ui/encounter.rs` (56), the guards in `ui/screens.rs` (`on_run_start`, `on_level_up`), the loops
in `client.rs` (1148), `dump/json.rs` (127) and `dump/mod.rs` (141), and core's refusal of
actions after the end. The other reads of `death` (about 150, the mid-turn guards) stay: `Depart`
ends the turn, so none of them runs after a victory. Places that mean the death itself (the
death screen, the graveyard's `[[fallen]]`, the burning) keep reading `death`. `screens::on_victory` (beside `on_death`, before `on_level_up`) opens the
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
objective = "Find the ducal ring of Ascmearc, which the last duke keeps, and carry it out over Beorggeat."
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

The fated unique's own load checks (`content/unique.rs`, V1), so that there is exactly one ring:

- it has **exactly one placement** in content: a gear line of its home creature (the one that
  stands at its `home`);
- it is not in the drop pool (no `pool = true`);
- no quest's `bring`, `deliver`, or reward `items`, no trader's offer (`uniques = { ... }`), no
  kit, no vault or level placement, and no other creature's gear line names it.

`wish` stays a developer tool outside these rules.

### 6.2 Which one is offered

`World::victory_here()` (one function, read by the perception and by `Action::Depart`): the rows
of the run's campaign whose place is the player's cell and whose conditions all hold, the
highest `rank` first. The dialog and the screen are that row's. Two rows at one place with
different conditions are two victories, the better one taken when both are met.

When none is met, `World::closed_here()` gives the line `<` is refused with: the `closed` line of
the row at the player's cell with the **lowest `rank`**, met or not (§5.2). A row's `closed` is
required only of the lowest-ranked row at each place (a load check); a higher row may leave it
out.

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
them and the wiki's creature tables state them. His gear lines: the ring (§4.1), carried; his arms and
armour as a duke's, rolled as gear is.

What makes him a person rather than a bag of hit points stays inside existing rules: a lord's
own words heard as he fights, through the `mutter` lines a creature's `[[dialogue]]` already
gives its type, if the content wants them; a guard of his dead household placed with him in the
hall vault. No new creature rule is asked for here.

**Bound to his castle**, in data: his file says **`budge = "never"`** (a lord gives way to no
one). The stair-follower rule already leaves out a type that keeps its place, `budge` other than
`always`, and a layer boss (`world/levels/stair_followers.rs`, its module docs), so he never
follows the player off his floor. That closes the one way he could reach a forgotten floor: a
Pit the player's miscast portal opens in his hall. No new code. If #2642 makes him the castle's
layer boss instead, its rule (`world/levels/layer_boss.rs`: keeps to its lair) does the same, and `budge`
stays as written. The return (§4.4) stays the backstop.

### 7.2 The castle on the map

The south-east corner of the overworld today is Grægsæ's water. Checked on the map: the Grægsæ
region is `[97, 45, 119, 59]`; the water starts at about column 90 on rows 52 to 59 and at about
column 100 on rows 36 to 51, so the corner is solid lake. The land nearest it is about (99, 51) on
the east shore and (89, 58) on the south.

Taken (the owner's south-east): the castle stands on **an island near (113, 56)**, reached by a
causeway of about **14 `road` cells from the east shore at about (99, 51)**. It fits #2642 §7.5
("At the overworld's boundaries"): a road cell with lake to its north and south gets water bands on
those sides and a way port at each end (its rule 1, walkable neighbours); the causeway stays inside a
region, so the overworld test passes; the island is more than six cells from Steorratorr (103,
40) and from every other place. The castle's cell is a location under #2642 §7.5, with a road
port toward it, drawn as a new legend character `K` with `terrain` the castle's (a new `castle`
overworld terrain, or `dungeon_entrance` until one is drawn), `to` the castle's first floor, a
`name`, and a `note` ("The seat of the dukes of Ascmearc. No banner has flown on it in living
memory."). The simpler alternative, Micelfenn's south shore at about (89, 58) (no causeway, 12
rows from Wyrtholm at (88, 46)), is not taken: it is south, not south-east. Open question 3.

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
- **The townsfolk**: one `lines` entry on the pass ("Snow came early on the pass, an' it ain't
  shiftin'. Me nan says it's the old duke's doin', 'im an' what 'e let up from under.") and one
  `mutter` on the pretenders ("Some lad in Holtwīc says 'is great-gran was the duke's by-blow.
  Says it after 'is third ale.").
- **The story's `errand` lines** (§3.1), including a pretender's agent.

**The lines about the snow already in the game** (§5.1), en and fi, checked against "this
winter's early snow will not go". Paths under `assets/campaigns/ascmearc/` for the English and
`assets/lang/fi/` for the Finnish:

| Line | English | Finnish | In V3b |
|---|---|---|---|
| Godgifu's `pass`: "...closes with the first snow and doesn't open till the thaw, and this year the snow came early..." | `data/dialogue/ceaptun.toml:209` | `dialogue/ceaptun.toml:146` | **rewritten**: the same, then a clause that this year's snow may not go ("...and this year the snow came early. The old folk don't like the look of it."); "for the winter at least" stays. Its `of` hash restamped |
| A townsfolk line: "Snow on Beorggeat already. Early, this year, ain't it." | `data/dialogue/ceaptun.toml:22` | `dialogue/ceaptun.toml:18` | kept: true as it stands |
| The road's townsfolk: "Snow on the pass. Nobody comin' in, nobody goin' out." | `data/dialogue/road.toml:21` | `dialogue/road.toml:18` | kept |
| The road chapter: "the last cart before the snow", "the snow a day behind you", "The snow caught you on the high road" | `data/background/08-road.toml:12, 18, 32` | `data/story.toml:170, 171, 173` | kept: the player crossed before the snow shut the pass |

No line says the thaw will come; only Godgifu's says when the pass usually opens, and it gains the
doubt.

No quest leads to the castle; no NPC is needed to find or to leave.

## 9. The wiki

The game stays vague; the wiki states it exactly.

- **`wiki/src/ascmearc.md`**: a section "Winning: the ducal ring", plain words first: you came
  for the ring; the last duke keeps it in the top hall of his castle in the south-east; carry it
  to Beorggeat and press `<` there to leave and win; a thief who lifts it off him wins the same;
  the snow on the pass does not go this winter, in any month, except for the ring's bearer; this
  is the first and least of the march's endings, and others are to come. A worked example box is
  not needed: there are no numbers.
- **The ring's facts, exactly**: it is never damaged, crafted, sacrificed, sold, stolen by a
  creature, or taken by an altar's tithe, and an escort will not take it; it may be dropped,
  given to an ally, or left anywhere; left on a floor of Grundlēas (or a Pit) that is then
  forgotten, wherever it lay there (on the ground, in a statue, in a pack), it goes back to the
  duke's hall. Its affixes are in the uniques' generated table (`uniques.md`) with the others.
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
   return in `forget_floor` (as a case of #2667's sweep, or building that sweep if V1 lands
   first, §4.4), the load checks of §6.1 on a fated unique, the tests of §4.5 on a showcase
   unique.
2. **V2 Victories** (core and client, showcase content): `content/victory.rs`, `World::victory`,
   `World::run_over()` and the seams of §5.4 moved onto it, `victory_here` and `closed_here`,
   `Action::Depart`, `PerceptionView::departure`, the `QuestKind::Errand` entry, the dialog, the
   victory screen, `[[departed]]` and the Graveyard screen, the snapshots, a replay that wins on
   a showcase row.
3. **V3a The last duke** (content; **needs #2642**, still a draft: its castle kind, the castle
   branch, and §7.5's locations and causeway): the castle and its causeway on the overworld, the
   duke (`budge = "never"`), the ring carried, the Beorggeat row with its quest log entry, the
   arrival's sentence, en and fi, the wiki of §9, and a replay that takes the ring off a placed
   duke (`wish` and `travel`) and departs. This makes the victory playable.
4. **V3b The march talks of him** (content, after V3a): the errand chapter (§3.1), Godgifu's and
   the reeve's topics, the townsfolk lines (§8), and the rewrite of the snow lines listed in §8,
   en and fi.

The order is V1, V2, then V3a once #2642 has merged, then V3b. V1 and V2 ship nothing a player
sees in the Ascmearc; the quest log entry comes with the row in V3a, together with the ring and
the duke, so no release ever asks for a ring no level places.

## 11. Open questions

Each has the default this design takes if the owner says nothing.

1. **Why the pass opens.** Default: the pass is seasonal, as the game already says, but this
   winter's early snow will not go, in any month: what the duke's broken oaths let up from below
   holds it. The ring, the seal of the march the dukes kept the gate by, lets its bearer by
   (§5.1). One line rewritten (Godgifu's), the others kept (§8).
2. **The ring alone, or the duke dead too?** The duke carries the ring (`keep = "carry"`, the
   owner's "a trophy he carries"), so a thief can lift it (§4.1). Default: the ring alone; a
   thief who lifts it off him and runs wins the same minor victory. Is that in the spirit of "the
   ring is a trophy"? The alternative is a second condition on the row (`slain = ["last_duke"]`,
   §6.3's kind, added for it).
3. **Where in the south-east.** The corner is lake today. Default: an island near (113, 56) with
   a causeway of about 14 road cells from (99, 51), as #2642 §7.5 allows (§7.2); the alternative
   is Micelfenn's south shore at about (89, 58).
4. **The departed in the Graveyard screen.** Default: listed with the fallen under the same
   title; the alternative is a page of their own.
