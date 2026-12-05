# Ascmearc — The rite: Consecrate and Defile

Design for #2197, written against `origin/main` at 55c67f138 with prayer's S5 (PR #2194, not yet
merged) and the streamlined prayer design (`docs/design/prayer-streamlined.md`, PR #2202,
approved 2026-11-29; "prayer" below) read. Slices R1, R2, and R3 are built (`docs/dev/faith.md` "The rite").

**Superseded in part** (#2926, `docs/design/faithless-priest-paladin.md` §1, the owner
2026-12-04: "just make those altars faithless"): who holds the rite is the sign of the alignment,
not the faith; there is no gate, strain, wrath, attempt, or priced row; at any altar but an old
one the rite makes it an old altar; every use, ground or altar, is the rite's deed
(`consecrate`, `desecrate`), with no once-a-level limit and no `dedicated_*` deeds. The altar
rows below are marked so; the ground (§4) and the town (§6) stand.

**This document is the one home of the rite.** Prayer's own text on it is a pointer here. It
does not design prayer: piety, the standings, the price, the strain, heresy, conversion, and the
divine wrath table are prayer's, and every number below that comes from there says so.

**The owner's brief** (binding, 2026-11-29): "obviously consecrate is not the mechanic to turn
altars to evil. we need defile or something for that." And, the same day: "let's allow
consecrate and defile to also convert unspent old altar, but that should have a hook"; "allow
consecrate and defile attempts on dedicated altars. defile autoflips a wicked altar, consecrate
autoflips a hallowed altar. doing it evil->good and good->evil should be risky."

**The owner's answers to the first draft** (binding, 2026-11-29; §8 marks each decision):

> 1 defile/häpäise
> 2 priest of wicked god instead of consecrate. if they convert, the ability changes to
> appropriate.
> 3 caster need to be just in good standing with their god to defile/consecrate
> 4 no, only wicked priests
> 5 yes, its just wicked counterpart of consecrate for this purpose
> 6 these numbers are a fuckin joke, there was another agent working on these
> 7 there is no exceptions. doing it in city causes a city to turn hostile
> 8 idk, it just needs to be opposite of consecrate. other designer is working on details of
> prayer. do not focus on praying in this
> 9 you need to look at the other agents work for numbers
> 10 other agent is implementing a divine wrath table, roll on that. all divine punishment is
> generated from that table
> 11 look at other agents work
> 12 alignment numbers probs need to be larger
> 13 i do not care
> 14 it should be a roll on divine wrath table instead, to make it different than just spending
> the altar first
> 15 free for both sides. it's basically based on the dualistic theology of our world (all
> hallowed gods are one, and all wicked gods are one)

**Out of scope**, unchanged: prayer and everything in it, shrine stones, the Sanctuary ability,
Communion with the dark, what creatures do (no creature works a rite), the old altar's gamble.

**Every number is data** (the owner, 2026-11-29: "I want all religion related numbers in toml
files, so they are easy to tweak and they are moddable"). No number of the rite is a constant in
code: each lives under the file and key §9 names, the code reads it, and a slice that needs a
new number adds its key there. The numbers are hidden in the game; the wiki's tables are
generated from the same files. Saves are pinned to the version, so nothing needs a shim.

## Contents

1. What exists today
2. The rite in one page
3. Who works it
4. The ground
5. The altars
6. The town
7. Deeds, text, wiki
8. Owner decisions
9. Numbers: where each lives, taken and proposed
10. Slices and tests

## 1. What exists today

- **Consecrate** (`assets/data/talents/consecrate.toml`; priest 9, paladin 12; 15 mana, one
  minute under the rest's loop; `alignment = { min = "neutral" }`): lifts an unholy room
  (`unholy = true`: cursed, draining, haunted) or, standing in none, the level's unholy effect
  (`LevelState::pervading`), for good; `Deed::Consecrated` (`world/classes/consecrate.rs`).
- **Prayer S5** (#2194) gives it a second target: an old or a spent altar on or beside the
  player becomes a living hallowed altar named for the player's faith, for a goodly faith only.
  The deeds for both sides are in its data (`dedicated_holy` / `dedicated_dark` in
  `piety.toml`: +8 on the side given to, −5 on the other; alignment's `dedicated_good = 20`,
  `dedicated_evil = -20`).
- **A priest always has a side.** The priest's class needs a faith with a face (`faith = "any"`),
  a face gives the side (holy good, dark evil), and the paladin's needs a holy one.
- **A wicked priest holds Consecrate today**, which displeases their god (the wicked base's
  `consecrate = -5`), and has no rite of their own.
- **Only special rooms keep a record** (`SpecialRoom`: an effect over a box or a list of cells,
  `LevelState::rooms`). A plain room keeps none.
- **A wronged shopkeeper joins the `outraged` faction** (hostile to the player) by
  `faction_override` and never trades again (`world/people/shop.rs::outrage`); it is never
  forgiven. A town is data (`content/town.rs::TownDef`: its `people`, its `levels`;
  `Content::town_at(level)`): Cēaptūn and Gimmwīc.
- **Prayer** (not built; its slices T1–T4) gives: piety within ±1000, seven standings, the
  strain as "how angry the heavens are", and the one divine wrath table.

## 2. The rite in one page

One rite with two names. **Consecrate** is a goodly faith's; **Defile** (Finnish **Häpäise**) is
a wicked faith's. Each is the exact mirror of the other.

| | Consecrate | Defile |
|---|---|---|
| Who | a priest leaning good (score 1 or more) at 9; the paladin at 12 | a priest leaning evil (−1 or less) at 9 |
| Gate | none (superseded, #2926) | the same |
| Cost | 15 mana, one minute, interruptible | the same |
| The ground | lifts an unholy room, else the level's unholy effect | lays a curse on the ground around you; worked again on unholy ground, over the whole level |
| Any altar but an old one (superseded, #2926) | becomes an old altar, no god's | the same |
| An old altar | nothing to do: refused free | the same |
| In a town | an altar made old turns the town on you | the same, and so does cursing its ground |

There are no exceptions: a church's home altar is an altar like any other.

**Why the sides are what matters.** The world's theology is dualistic: all hallowed gods are
one, and all wicked gods are one. The churches are names and customs. So an altar within your
side is already your god's, and making it your church's robs nobody: it is free, nothing
answers, no church minds, and nobody in a town looks up. Across the sides the rite is one god's
strength against the other's, and everything that can go wrong is there.

## 3. Who works it

**The priest holds one of the two, by their faith's side** (D2). The priest's level-9 line
grants both talents; each talent carries its side (`side = "good"` on `consecrate`, `side =
"evil"` on a new `assets/data/talents/defile.toml`: a new talent field, "held only while the
character's faith is of this side"). The talent list, the abilities menu (the Faith group), and
`use:` see only the one held. A Mynster sister never sees Defile; a priest of the Dark, the
Howl, the Weaver, the Never-Full, the Reckoner, or the Old Scales never sees Consecrate.

**Conversion swaps it.** When heresy converts a priest to the other side (prayer's rule), the
same field hands them the other rite from that moment: nothing else is written.

**Wicked priests only** (D4). The paladin keeps Consecrate at 12 and is never offered Defile: a
paladin's class holds only holy faiths, and heresy never converts one. The laity gets neither.
A later wicked class takes Defile with one line in its file.

**The gate is the standing** (D3): the rite is answered only for a character **in good standing
with their god: Heard or better, piety 0 or more** (prayer's bands; the same line prayer draws
for an answered prayer). Below it, the rite is not answered: a cast's time, the faith's
`unheard` line, no mana spent, nothing done; as an unheard prayer.

**No alignment gate.** Consecrate's `alignment = { min = "neutral" }` goes. A Kind priestess of
the Dark may defile and a Callous Mynster priest may consecrate; alignment answers through the
deed (§7).

The rite is not a prayer: it takes no piety, it is no heresy, and it converts nobody.

## 4. The ground

**Consecrate** is as built: it lifts the unholy room the priest stands in, else the level's
unholy effect, for good.

**Defile is the reverse** (D5, D8), and uses one existing effect, **cursed** (the dead rise:
`rise = { faction = "undead", after = "2m" }`, `unholy`), the one unholy effect that already
lies over rooms and over whole levels:

1. Standing on ground no special room covers, Defile lays a **cursed room** there: a new
   `SpecialRoom` of the `cursed` effect over the walkable cells within **4** steps of the
   priest that no door or wall separates from them (`[rite] reach = 4`). A plain room keeps no
   record to curse, so the rite makes its own.
2. Standing in an unholy room (one it made, or any cursed, draining, or haunted room), on a
   level with no level-wide effect, Defile lays the curse **over the whole level**
   (`pervading`).
3. Refused free otherwise: in a special room of another kind (a shrine, a forge, a hoard), on a
   level already under a level-wide effect, on the overworld.

Defiled ground is cursed ground like any other: the dead rise there, creatures treat it as they
treat any cursed room, look mode names it, and **Consecrate lifts it**. Communion with the dark
reads it as it reads any unholy place; that follows from prayer's rule and nothing is added
here.

**Which target the rite takes.** Consecrate keeps S5's order: unholy ground first, then an altar
on the next use. Defile takes an altar it can take first (the cell the priest stands on, then
`Dir::ALL`), and the ground only where there is none: lifting a curse is always wanted beside
an altar, and laying one is not.

## 5. The altars

Each rite gives an altar to the priest's own church, on the priest's side. The altar on or
beside the priest decides what the rite is:

Superseded (#2926, `docs/design/faithless-priest-paladin.md` §1): every altar but an old one,
whatever its faith, becomes an old altar, no god's; an old one is refused free; in a town the
town turns (§6). The rows below, and §5.1 to §5.6, are history.

| The altar | The rite | Roll | Beyond mana and a minute |
|---|---|---|---|
| **spent** | wakes it | none | nothing |
| **living, of your side**: another church's, an unnamed one, a home altar | becomes your church's | none | nothing, and no deed |
| **old, still answering** | taken | none | a wrath roll (§5.3) |
| **living, of the other side**, a home altar included | an attempt | 50 % | a wrath roll, win or lose (§5.4); a town turns (§6) |
| already your church's | refused free | | |

Taken, the record is `Altar { side: the priest's, faith: Some(the priest's) }`, the cell the
living `altar`, its light the faith's `glow`. Items lying on it stay. From then on it is an
altar of that side like any other, and prayer's rules read it.

### 5.1 Spent altars: free

Any `spent_altar`, whatever it was. Nothing listens there, so nothing answers. S5's rule.

### 5.2 Your own side: free (D15)

Consecrate on a hallowed altar, Defile on an unhallowed one. At the end of the minute it is
named for the priest's church. No roll, no wrath, no dialog, **no deed** (the god already had
it), and no church or town minds (§2's theology). A home altar keeps its `home` mark: the house
still stands around an altar of its side.

### 5.3 An old altar that still answers: a wrath roll (D14)

A spent altar is a stone; an unspent old one still has something in it. The rite always
succeeds, and what lived there answers once: **one roll on the divine wrath table**. This is
what makes taking it different from spending it first: the gamble may give a boon, nothing, or
a bane and may break the altar; the rite gives the altar for certain and a bane for certain.

How the roll is made is §5.5. The rite adds **100** strain first (`[rite] old = 100`).

### 5.4 The other side's altar: an attempt (D6, D10, D11)

Defile on a hallowed altar, Consecrate on an unhallowed one. At the end of the minute, in this
order:

1. **The roll: 50 %** (`[rite] turn = 50`), one draw keyed `rite/turn/<x>,<y>`. Nothing weights
   it: the standing is the gate (§3), not the odds.
2. **Won**: the altar is the priest's church's, on the priest's side; the deed is done (§7); a
   home altar loses its `home` mark. **Lost**: the altar stands as it was, no deed; the mana
   and the minute are gone, and it may be tried again at the whole price.
3. **The altar's god answers, win or lose: one roll on the divine wrath table** (§5.5). The
   rite adds **200** strain first (`[rite] other = 200`).
4. **In a town, the town turns on the priest**, win or lose (§6).

Nothing else happens across the sides: no piety with any god moves, no church keeps a book.

### 5.5 The wrath roll

All divine punishment is one roll on prayer's table (`data/outcomes/divine_wrath.toml`), and the
rite's is made exactly as prayer's two are, by the same function (`world/faith/wrath.rs`):

- **The strain picks the tier**, read after the rite has added its own: to 400 minor, 401 to
  600 moderate, above 600 great (prayer's thresholds).
- One draw by weight within the tier, keyed `wrath/rite/<n>` (the run's count of wrath rolls).
- The rite's own line is said in place of the face's `wrath` line (§7.2): it is not the
  priest's own god that strikes.

The rite is the table's **third trigger**, beside asking too much and heresy.

What that plays like, from no strain (a point of strain passes every 5 minutes, prayer's pace):

| The priest | Strain after | Tier |
|---|---:|---|
| takes one old altar | 100 | minor |
| takes four old altars in a row | 400 | minor; the fifth is moderate |
| attempts the other side's altar once, or twice in a row | 200, 400 | minor |
| a third attempt in a row | 600 | moderate |
| a fourth | 800 | great |
| three prayers, then one attempt | 500 | moderate |

So a lost attempt retried at once climbs the table exactly as hurried heresy does, and a priest
who waits meets the least of it. The strain the rite adds is also strain for prayer: a priest
who has just fought for an altar has stirred the heavens, and their next prayers find them
stirred. A great roll can kill. If the priest dies of a won attempt's roll, the altar stays
turned.

### 5.6 The question

The two priced rows ask first, through the one parameterized dialog (opened by `input` before
the action, as a step's dialogs are, `ui/step_dialogs.rs`; `use:` in action text acts without
asking). Options **Go on** / **Leave it**; leaving spends nothing. Words only:

| Row | Says |
|---|---|
| old altar | "Something old still listens here. It will not go quietly." |
| the other side's | "This altar has a god, and it is not yours." |
| and, when the roll would be moderate or great | "The heavens are already stirred against you." |
| and, in a town | "The town will not forgive it." |

The free rows begin at once.

## 6. The town

No altar is exempt (D7). What protects a town's altar is the town.

**What turns it.** At the end of the minute, on a level that belongs to a town
(`Content::town_at`), either of:

- an **attempt on a living altar of the other side**, won or lost;
- Defile **cursing the ground** (§4).

A free rite does not: waking a spent altar, taking an old one, or a flip within the side
(a Glimmering sister may take the Mynster's own altar in Cēaptūn, and nobody minds: §2).
An interrupted rite turns nobody.

**What "hostile" is**, in systems that exist (`World::outrage_town`, new, beside `outrage`):

- the town's id is written to a saved set on the run (`Progress::outraged_towns`);
- every creature on the town's `levels` that is not the player's own (allies, companions,
  servants) and not already hostile joins the **`outraged`** faction by `faction_override`, as a
  wronged shopkeeper does; creatures made on those levels later join it as they are made;
- every open shop there is **outraged** through `outrage` (`ShopStatus::Outraged`): it trades no
  more;
- the line "Cēaptūn will not forgive this." (the town's name).

Hostile folk do not talk, so the town's services, quests, and temple are closed by rules that
exist. No alignment or piety is added for it: the rite's own deed is the sin.

**How long: for the rest of the run** by default, as a wronged shopkeeper's outrage is; the
length is data (`prayer.toml` `[rite] town = "forever"`, or a duration: §9).

**No softlock.** The player can already kill or outrage every one of a town's people; this adds
no new way to lose them. The slice that builds it checks the victory's steps against the two
towns and says so in its PR.

## 7. Deeds, text, wiki

### 7.1 Deeds (D12)

Alignment runs −1000 to 1000 in bands 250 to 350 wide (neutral −149 to 149, kind from 150,
callous from −150, good from 400, evil from −400), a deed in the direction the score leans is
diminished, and the gravest sins are −100 to −300. At ±20 a rite was a tenth of a band. The
proposal makes one altar a visible step and two a band:

| The act | Deed | Alignment | The priest's own god |
|---|---|---:|---:|
| Consecrate lifts a room or a level | `consecrate` (built) | **+50** (was +20) | +8 as built |
| Defile curses ground, the first time on a level | `desecrate` (new) | **−50** | wicked base +8 |
| Consecrate takes a spent, old, or other side's altar | `dedicated_holy` (S5) | **+100** (was +20) | +8 (the Mynster +10) as built |
| Defile takes a spent, old, or other side's altar | `dedicated_dark` (S5) | **−100** (was −20) | +8 as built |
| a flip within the side; a lost attempt | none | 0 | 0 |

From dead neutral, two altars make a priest Kind or Callous; one does for anyone a third of the
way there. Piety's worths are prayer's (deeds keep their worths): at a prayer's price of 50, an
altar is a sixth of a prayer.

`desecrate` counts **once a level** (the first ground a priest curses there; a saved mark on
the level): unholy rooms to lift are few, and plain ground to curse is everywhere.

### 7.2 Text (D13)

In `assets/lang/en/messages/classes.toml` beside Consecrate's, translated into `assets/lang/fi/`
in the same PR. No line says a number.

| Key | English | When |
|---|---|---|
| talent `defile` | name "Defile"; "Work a dark rite for a minute (an ability, paid in mana). At an altar, it becomes your god's: a cold one or another dark god's goes quietly, an old one that still answers or a hallowed one does not. Elsewhere, the ground around you is cursed; on cursed ground, the whole level." | the menu |
| `begin_to_defile` | "You begin the dark rite." | begun |
| `altar_defiled` (role `faith`) | "The altar is the Dark's now." | an altar taken; `altar_consecrated`'s pattern |
| `ground_defiled`, `level_defiled` | "The ground sours under your hands." / "The curse runs out through the whole place." | §4 |
| `old_altar_answers` | "Something old in the stone answers you." | before §5.3's roll, either rite |
| `altar_turns` | "The altar's light gutters, and its god turns on you as it goes." | a won attempt, before the roll |
| `altar_holds` | "The altar's light flares, and holds. Its god has seen you." | a lost attempt, before the roll |
| `town_outraged` (role `town`) | "Cēaptūn will not forgive this." | §6 |
| `nothing_to_defile` | "There is nothing here to defile." | refused free |
| `stop_the_rite` | "You break off the rite." | interrupted; Consecrate's pattern with who came |
| the dialogs | §5.6, in `assets/lang/en/ui/step_dialogs.toml` | |

Consecrate's description gains its rows the same way. Nothing new is drawn: the altar's light
is the faith's `glow` (in `lights.toml` since S3), cursed ground is a cursed room. No golden.

### 7.3 Wiki and docs

Each slice edits its facts' homes: `wiki/src/altars-forges-springs.md` (the rite's table, the
attempt, the wrath roll, the town), `cursed-and-hallowed.md` (defiled ground),
`class-priest.md`, `alignment.md` and the generated alignment and piety tables, the wrath
table's page (the third trigger), `wiki/TERMS.md`; `docs/dev/faith.md` ("Consecrate and
shrines"), `special-rooms.md`, `alignment.md` (the band rule no longer names Consecrate),
`shops.md` and `npcs.md` (the outraged town), `piety.md`, `talents/README.toml` (`side`, the
`defile` effect), `spec/12-character.md`.

## 8. Owner decisions

| # | Question | Decided | Whose |
|---|---|---|---|
| D1 | The name | Defile (`defile`); Finnish Häpäise | **Owner** |
| D2 | Who gets it | a priest of a wicked faith, in Consecrate's place at 9; conversion swaps the rite held (§3) | **Owner**; proposal (the talent's `side` field) |
| D3 | The gate | good standing with your god, for both rites: Heard or better, piety 0 or more. No alignment gate; Consecrate's band goes | **Owner**; proposal (Heard is "good standing"; not heard costs a cast's time) |
| D4 | Others | wicked priests only; the paladin keeps Consecrate | **Owner** |
| D5 | Is it Consecrate's counterpart in everything | yes: the same cost, targets, and rules, mirrored | **Owner** |
| D6 | The other side's altar | an attempt at 50 %, unweighted; the first draft's odds table is gone | **Owner** (use prayer's); 50 % is prayer's first-draft number |
| D7 | Exceptions | none. A town turns hostile (§6) | **Owner**; proposal (what turns it, what hostile is, for the run) |
| D8 | Rooms and levels | Defile curses ground as Consecrate lifts it (§4) | **Owner** (the opposite); proposal (cursed, the reach of 4, room then level) |
| D9 | Cost | Consecrate's: 15 mana, one minute; no piety | as built |
| D10 | Punishment | always a roll on the divine wrath table; the gamble's banes are not used | **Owner**; proposal (the strain the rite adds picks the tier) |
| D11 | A god's anger across the sides | that roll and nothing else: no church's book, no piety with another god | **Owner** (prayer's model) |
| D12 | Deeds | alignment ±100 an altar, ±50 the ground (§7.1); piety as prayer keeps it | **Owner** (larger); proposal (the numbers) |
| D13 | Text and glow | §7.2; nothing new drawn | owner does not mind; the simplest |
| D14 | An unspent old altar | taken for certain, one wrath roll; no grudge, no status, no second kind of altar | **Owner** |
| D15 | Your own side's altar | free for both rites, for the dualistic theology; no deed, no friction between churches of a side anywhere in the rite | **Owner**; proposal (no deed) |

**Cut from the first draft**: the odds by standing and the step for a named altar; the gamble's
banes as the rite's; Begrudged and the grudge on the gamble; the burst; wrested altars at a
quarter strain; the church's book; the home and pilgrimage exceptions; the alternatives A and B.

Open, not blocking: whether a town's outrage should ever end (default: no, as a shopkeeper's);
whether a settlement without a town file (Holtwīc) should have one so the rule covers it
(default: when wanted, one file).

## 9. Numbers: where each lives, taken and proposed

Every number of the rite, its file and key. None is a code constant (the rule in this
document's head); the rite's own keys are one table, `[rite]` in `assets/data/prayer.toml`.

| What | Value | File and key | From |
|---|---|---|---|
| Mana, time | 15, one minute | `talents/consecrate.toml`, `talents/defile.toml`: `effects = [{ kind, mana = 15, time = "1m" }]` | as built |
| The level it comes at | priest 9, paladin 12 | `classes/03-priest.toml`, `06-paladin.toml`: `abilities` | as built |
| Which side holds which rite | good, evil | the two talent files: `side` | proposed (the field) |
| The gate | Heard | `prayer.toml` `[rite] standing = "heard"` (a band id) | owner; Heard proposed |
| Where Heard begins | piety 0, on the ±1000 scale | `piety.toml` `[[band]]`, `normal` | prayer |
| Not heard | a cast's time | the rule prayer's unheard prayer uses, no number of its own | prayer |
| The attempt's odds | 50 % | `prayer.toml` `[rite] turn = 50` | prayer's first draft |
| Strain an old altar adds | 100 | `prayer.toml` `[rite] old = 100` | proposed (a prayer's `strain`) |
| Strain an attempt adds | 200 | `prayer.toml` `[rite] other = 200` | proposed (prayer's `heresy_strain`) |
| The wrath tiers | to 400 minor, to 600 moderate, above great | `prayer.toml` `[wrath] moderate = 401, great = 601` | prayer |
| The wrath outcomes, weights, dice | seventeen rows | `outcomes/divine_wrath.toml` | prayer |
| The strain's pace | a point every 5 minutes | `prayer.toml` `decay = "5m"` | prayer |
| The effect Defile lays | cursed | `prayer.toml` `[rite] ground = "cursed"` (a room effect id) | proposed |
| Its reach | 4 steps | `prayer.toml` `[rite] reach = 4` | proposed |
| What the cursed ground does | the dead rise after 2 minutes | `room_effects.toml`: `cursed` | as built |
| How long a town stays hostile | for the run | `prayer.toml` `[rite] town = "forever"` (a duration, or `"forever"`; a duration ends the outrage of the town's folk and shops when it has passed) | proposed |
| The faction a town joins | outraged | `shops.toml` `outraged` | as built |
| Which levels are a town | Cēaptūn, Gimmwīc | a campaign's `data/towns/*.toml`: `levels` | as built |
| Alignment for an altar | +100, −100 | `alignment.toml` `[shift] dedicated_good`, `dedicated_evil` | proposed (S5 has ±20) |
| Alignment for the ground | +50, −50 | `alignment.toml` `[shift] consecrate`, `desecrate` | proposed (built: +20) |
| Piety for an altar | +8 own side, −5 the other; the Mynster +10 | `piety.toml` `[side.*] deeds`: `dedicated_holy`, `dedicated_dark`; a faith file's `[faith.piety]` | S5, kept by prayer |
| Piety for the ground | +8 | `piety.toml` `[side.good] consecrate`, `[side.evil] desecrate` | built; `desecrate` proposed |
| A prayer's price, for scale only | 50, or 5 % of piety if more | `prayer.toml` `price` | prayer |

**Proposed here**, each flagged in §8: the rite adding strain at all (prayer says how a prayer
moves the strain, not how a rite does; the alternative is a fixed tier per row, `old =
"minor"`, `other = "moderate"`, in the same table); the alignment numbers; `desecrate` and its
once a level; the ground's effect and reach; the town's outrage and its length.

## 10. Slices and tests

One PR each, green and playable alone, each from `main` after what it needs has merged. They
take the place of prayer's slice T5. **Each slice adds the keys of §9 it uses to their toml
files, reads every number from there, and generates its wiki table from the same data; a
reviewer refuses a number written in code.** A loader test per slice changes each key and sees
the rite follow it.

| # | PR | Needs | Touches |
|---|---|---|---|
| **R1** | **Defile, the gate, the free rows**: the talent and its `side` field, the priest's table, `ClassActive::Defile`, the standing gate on both rites and Consecrate's band out, spent altars and flips within the side for both rites, home altars open, the alignment numbers. An unspent old altar stays as S5 takes it until R2 | #2194; prayer T1 (the standings) | `talents/defile.toml` (new), `consecrate.toml`, `classes/03-priest.toml`, `content/talent.rs`, `world/classes/rite.rs` (new: the altar search and rows, shared), `defile.rs` (new), `consecrate.rs`, one line each in `class_ability.rs` and `ability.rs`, `data/prayer.toml` (`[rite] standing`), `content/prayer.rs`, `alignment.toml`, `messages/classes.toml` |
| **R2** | **The priced rows and the town**: the old altar's roll, the attempt, the rite's strain and the third trigger, the dialog, `outrage_town` | R1; prayer T2 (the strain's numbers, the wrath table, `wrath.rs`) | `rite.rs`, `world/faith/wrath.rs`, `data/prayer.toml` (`[rite] old`, `other`, `turn`, `town`), `world/people/shop.rs` and a small `world/people/town_outrage.rs`, `Progress`, `travel::make_creature` (one read), `ui/step_dialogs.rs` |
| **R3** | **Defiled ground**: the cursed room, the level, `desecrate`, the town turning for it | R1; R2 for the town (landing first, it is refused in a town) | `defile.rs`, `data/prayer.toml` (`[rite] ground`, `reach`), `content/room_effect.rs` (a room made in play), `piety.rs` and `piety.toml`, `alignment.toml`, the level's mark |

**The swap on conversion** needs prayer T4 (the faith writable in play) and R1; whichever lands
second adds its test.

Saves and determinism: a talent field, a `Spent` variant, the set of outraged towns, a mark on
the level, rooms made in play; all pinned to the version. Draws: one per attempt
(`rite/turn/<x>,<y>`) and one per wrath roll (`wrath/rite/<n>`), plus the outcome's own.

**Tests.** R1: a wicked priest lists Defile and not Consecrate, a goodly one the reverse, the
paladin Consecrate only; not heard at −1 (a cast's time, no mana) and answered at 0, for both
rites; a Callous Mynster priest consecrates; a spent altar woken for each side (record, glow,
deed, alignment by the new numbers); a flip within the side with no draw and no deed, a home
altar among them keeping `home`; the priest's own altar refused free; interruption; a menu case
in `ui/screen_snapshots.rs`; a replay with `use:defile`. R2: an old altar always taken, 100
strain, one roll in the tier the strain gives (at 400 and 401, 600 and 601); the attempt's two
branches by key (the altar, the deed, `home` cleared on a win; nothing on a loss), 200 strain
and one roll on each; a retry climbing the tiers; no gamble outcome ever drawn; the town
outraged on a won and a lost attempt and not by a flip, a spent, or an old altar; its people,
shops, and a creature made later; allies left alone; the dialog's text snapshots (plain,
stirred, in a town); save and replay. R3: the room's cells at a door and a wall; the level on
the second use; each refusal; the dead rising there; Consecrate lifting it; `desecrate` once a
level; the altar taken before the ground; a town outraged. No golden.
