# Ascmearc — Sacrifice and worship

**Built; this file is history.** Current behaviour is in spec §12 "Piety", `docs/dev/prayer.md` "Worship" and "Sacrifice", and `docs/dev/piety.md`.

A short draft, written against `origin/main` at 60960781b, on top of the approved
`docs/design/prayer-streamlined.md` (#2202: piety within ±1000, the standings, the price of 50
or 5 %, the strain as "asking too much", the one divine wrath table) and with the draft
`docs/design/defile.md` (#2198) read. Nothing here is implemented.

**The owner's brief** (2026-11-29, binding):

> each religion accepts different things, all accept coin. Some might accept living things.
> Altar should be walkable. If altar has stuff on it when player prays on it, it takes precedence
> over asking for an offer. It sacrifices everything on the altar to buy some piety, and perhaps
> eat some strain too. Sacrifices have some inherent risk: trying to sacrifice spider or spider
> corpse to the drow goddess should warrant a roll on divine wrath table, for example (add some
> strain based on how serious the offense to that god, and then roll the table).
> Praying on an altar when there is nothing to ask for... should not cost anything. If there is
> no need detected, it should fall back to "you worship your god" kind of thing and that gives
> little piety, up to some cap (100 or so). On cap, it should give small hint that the worship
> is no longer giving anything.

**Also the owner's, since #2202**: the dawn no longer mends or fades piety, and the classes'
resting values are gone (everyone starts at 0). Piety moves only by deeds, prayer, heresy, and
now **sacrifice** and **worship**. So these two are also the road out of a god's silence.

**It amends**: `prayer-streamlined.md` §2.1 ("moves four ways"), §2.5 (the wrath table gains a
trigger, beside prayer's two and the rite's), and D29 (offerings come back, in this shape);
`religions.md` Q12 ("sacrifice stays out"). It changes nothing in `defile.md`: the rite is a
talent, sacrifice and worship are the plain Pray, and they never meet. Every number is data
(§2.6), hidden in the game, exact in the wiki.

## 1. What the player sees

- **Lay things on an altar of your side and pray.** Your god takes what it wants, and its
  regard for you rises. A god that has heard too much from you is soothed by it. Every god
  takes coin. Each takes other things of its own: the Never-Full takes food and flesh, the
  Spark takes worked steel, the Glimmering takes gems.
- **Some dark gods take the living**: a creature lying helpless on the altar, or one that
  follows you.
- **What your god does not want stays where it lies.**
- **Some things insult your god.** Lay a spider before the Weaver and she takes the whole
  offering, gives nothing for it, and her wrath falls on you.
- **Offerings come first.** While something your god will take lies on the altar, a prayer
  there is the sacrifice, not a plea. Pray again to ask.
- **Nothing to ask for? Then you worship.** It costs nothing and earns a little regard, once a
  day, until your god thinks moderately well of you. After that a line tells you worship has
  no more to give.

You decide: sell it or offer it; which god's tastes your loot suits; whether to risk a pile you
have not looked through; whether to walk to an altar each day.

## 2. The rules, with every number

### 2.1 Where, and in what order

Altars are walkable already (prayer S3; `docs/dev/faith.md` "Altars": Pray works on one or
beside it, a step onto one asks nothing). Things are laid on one by dropping them there.

Pray at **a living altar of your side** (any church's of your side, named or not) does the
first of these that applies:

1. **Sacrifice** (§2.2), if anything on the altar's cell is wanted by, or offends, your god.
2. **The prayer** as #2202 designs it (half price, 25), if your god hears you and something
   ails you that your standing can mend.
3. **Worship** (§2.5) otherwise: nothing ails you, or your standing cannot mend it, or your
   god does not hear you (Unheard, Shunned).

Each takes the prayer's minute. Sacrifice and worship work **at any standing**.

Everywhere else nothing changes, and things on the altar are not touched: the other side's
altar is heresy (#2202 §2.4), an old altar is the gamble, a spent altar is refused, and away
from an altar a prayer with nothing to mend is refused free as built. **Communion with the
dark** (an unholy place counts as an altar of your side) allows worship, not sacrifice: there
is no stone to lay things on. **The Big Ones** (no side, heard only at altars) sacrifice and
worship at any living hallowed or unhallowed altar: these are their only income. **The Frogs
Beyond** and the faithless do neither, as they do not pray.

### 2.2 Sacrifice

Your god's list is its side's base rows (`piety.toml` `[side.*]`) with its own over them (the
faith file), as the deed tables work. Each thing on the altar is one of three:

- **Wanted**: matched by an `offerings` row. Consumed.
- **Offensive**: matched by an `offences` row (it wins over an offering row). Consumed.
- **Unwanted**: everything else. **Left lying**, with one line. Uniques
  (`Stack::is_unique`) and anything a quest names are always unwanted, for every god.

**One measure: worth in gold.** A stack counts for its value (`Stack::value`: coins at face
value, magic not counted, as a shop reads it before its markup). A corpse counts for **10
gold a level** of its creature, a living creature for **30 a level**. A row's `worth` is a
percent of that (100 if not said). Then:

- **Piety gained** = the summed worth ÷ **10**, rounded down, never past 1000. So 500 gold of
  coin buys one prayer (50), 250 one prayer at the altar.
- **Strain eased** = the piety gained (100 %), never below 0. 100 piety of offerings wipes one
  prayer's strain.
- Nothing is mended, no price is taken, no strain is added.

A row matches by one key: `class` (an item class of `item_classes.toml`; never a corpse),
`object` (one object id), `corpse` (a creature tag, or `"any"`), `living` (the same).

**The living** (only for a god with a `living` row): the creature standing on the altar, if it
is your ally or cannot act (asleep, held, or otherwise helpless: the test
`world/combat/surprise.rs` makes). You pray from beside it. It dies by your hand (the kill's
deeds, alignment, and experience as any kill), leaves no corpse, and what it carried falls on
the altar, not part of this offering. A summoned creature is worth nothing and is not taken.
A god with no `living` row ignores a creature on its altar.

### 2.3 Offences

If anything on the altar offends your god:

1. **The offering is spoiled**: everything wanted and everything offensive is consumed, and
   it buys no piety and eases no strain.
2. **The strain rises** by the gravest offence's `strain` (one, not the sum).
3. **Divine wrath is rolled** once, its tier picked by the strain as for prayer (`prayer.toml`
   `[wrath]`: to 400 minor, to 600 moderate, above great). The draw is keyed
   `wrath/offence/<n>`.

No piety is lost beyond what the deeds already take (the Weaver's −5 for a spider killed
still counts for a living one).

### 2.4 What each god takes (first proposals, tuned in data)

Every side's base has `{ class = "coins" }` at 100.

| God | Takes besides coin (worth %) | Offended by (strain) |
|---|---|---|
| goodly base | | a sapient's corpse (200) |
| the Mynster | potions, light sources (100) | |
| the Hearth | food (200) | |
| the Spark | melee weapons, body armour, shields, helmets, tools, materials (100) | |
| the Glimmering | gems (150), rings, amulets (100) | |
| the Elder Light | nothing: it has no church | a beast's corpse (100) |
| wicked base | a sapient's corpse (100) | holy water (100) |
| the Dark | scrolls (100); the living: sapient (100) | a fiend's corpse (100) |
| the Howl | melee weapons (100); any corpse (100); the living: any (150) | |
| the Weaver | cloaks, rings, amulets (100); the living: sapient (100) | a spider, corpse or living (200) |
| the Never-Full | food (100); any corpse (200); the living: any (100) | |
| the Reckoner | coins (200), gems, materials (100); no corpses (its own row at 0) | |
| the Old Scales | gems (150); the living: any (100) | a dragon's corpse (500: moderate wrath at least) |
| the Big Ones | coins, food (100); no base | none |

### 2.5 Worship

At step 3 of §2.1. It costs nothing, adds and eases no strain, and never rolls wrath.

- **It gives 10 piety**, if your score is **below 100** (never past it) and you have not
  worshipped since the last dawn (06:00). It works from any depth below: a Shunned character
  at −1000 walks back to 0 in 100 days of worship, as the dawn used to carry them.
- **At 100 or above**: the worship line, then the hint: "Your god has all it wants of your
  worship."
- **Already today**: the worship line, then: "Your god has had your worship today."

The cap of 100 is mid-Favoured: worship alone keeps a character able to pray, four prayers at
the altar from the cap, and no further. The rest is deeds and offerings.

### 2.6 The data

| Number | File and key | Value |
|---|---|---:|
| Gold of worth per point of piety | `piety.toml` `[sacrifice] gold` | 10 |
| A corpse's worth, gold per creature level | `piety.toml` `[sacrifice] corpse` | 10 |
| A living creature's, gold per level | `piety.toml` `[sacrifice] living` | 30 |
| Strain eased, percent of the piety gained | `piety.toml` `[sacrifice] ease` | 100 |
| The piety from which an offering is said to be taken gladly | `piety.toml` `[sacrifice] great` | 50 |
| Worship's piety | `piety.toml` `[worship] piety` | 10 |
| Worship's cap | `piety.toml` `[worship] cap` | 100 |
| Worships a day that count | `piety.toml` `[worship] daily` | 1 |
| A side's base rows | `piety.toml` `[side.good]`, `[side.evil]`: `offerings`, `offences` | §2.4 |
| A faith's own rows | `faiths/NNN-id.toml` `[faith.piety]`: `offerings`, `offences` | §2.4 |
| A row | `{ class \| object \| corpse \| living = "...", worth = 100 }`, `{ ..., strain = 200 }` | |
| The wrath's tiers and rows | `prayer.toml` `[wrath]`, `outcomes/divine_wrath.toml` (#2202) | unchanged |
| The time | `prayer.toml`, the prayer's time (as built) | unchanged |

A faith's row replaces its side's row with the same key (worth 0 cancels it), as deeds do.
New on the character (`Progress`, saved): the day of the last worship that counted.

### 2.7 Words, and what is shown

Never a number. Lines of data in `prayer.toml` `[words]` by face, each faith free to say its
own in `[faith.words]` (English here; Finnish in the slice that adds each):

| Key | Holy | Dark |
|---|---|---|
| `sacrifice` | "Your offering is taken." | "The dark takes what you brought." |
| `sacrifice_great` (50 piety or more: `[sacrifice] great`, in `piety.toml`) | "Your offering is taken, gladly." | "The dark takes it, and wants more." |
| `spurned` (unwanted things left) | "Some of it lies untouched." | the same |
| `offended` (before the wrath's own line) | "Your offering is an insult." | the same |
| `worship` | "You worship." | "You bow to the dark." |
| `worship_full` | "Your god has all it wants of your worship." | the same |
| `worship_today` | "Your god has had your worship today." | the same |

Pray's description beside such an altar says what a prayer there will be: "Offerings lie on
the altar." or "You may worship here." It does not say whether an offering offends: the
faith's creed and the wiki do. The band notes ("You feel your god's regard warm.") follow as
for any move.

The wiki states it all exactly: a generated table of every god's rows (worths and offence
strains) from the data, the rates, the cap, and a worked example box.

## 3. Decisions, with defaults

| # | Question | Default |
|---|---|---|
| D1 | One measure of worth | gold value, 10 gold a point; corpses and the living priced per creature level. Alternative: a flat piety per item, which ignores quality |
| D2 | Which altars | a living altar of your side only. The other side's stays heresy and an old altar stays the gamble, and neither touches what lies there |
| D3 | Things the god does not want | left lying, with a line. Alternative: consumed for nothing, which punishes a dropped pack |
| D4 | Uniques and quest things | never taken by any god (no softlocking the win) |
| D5 | An offence in the pile | spoils the whole offering; the gravest offence's strain, one wrath roll. Alternative: the good things still count |
| D6 | Does an offence cost piety too | no: strain and wrath only, as the brief says |
| D7 | Strain eased | 1 for 1 with the piety gained. So coin buys off a tired god: 1000 gold wipes one prayer's strain |
| D8 | The living | an ally or a helpless creature standing on the altar; killed by your hand, with a kill's deeds and alignment; summons are worth nothing. Dark gods only (§2.4). Alternative: no living sacrifice in the first slices |
| D9 | The lists and worths of §2.4 | as written; first proposals, tuned in data |
| D10 | A pile with only unwanted things | no sacrifice: the prayer or the worship goes ahead |
| D11 | Worship: where | only at a living altar of your side (and under Communion). Away from one, "nothing to pray for" stays a free refusal |
| D12 | Worship: the cap | gives only while the score is below 100, and works from any depth below (it replaces the dawn's mend as the road out of silence). Alternative: only from 0 up, which leaves the Unheard deeds and offerings alone |
| D13 | Worship: spam | once a day counts, 10 a time, with its own hint line. Alternative: the cap alone, which makes four free altar prayers a ten-minute chore |
| D14 | The unheard at their altar | worship (no dead `unheard` line there) |
| D15 | The Big Ones and the Frogs | the Big Ones offer coin and food and worship at any living altar; the Frogs get nothing, as ever |
| D16 | A rotten corpse, an unidentified or cursed thing | all count like any other; nothing is identified by the taking |

## 4. Slices

Each one PR from `main`, numbers in data, a test loading each from its file, Finnish in the
same PR, the wiki's table generated, `docs/dev/faith.md`, `piety.md`, and `prayer.md` edited.

| # | PR | Needs | Touches |
|---|---|---|---|
| **K1** | **Worship**: step 3 of §2.1, the cap, the day, the three lines | #2202's T1 (the bands) and T2 (the price and the free refusal as designed) | `world/faith/altar.rs`, a new `world/faith/worship.rs`, `data/piety.toml`, `data/prayer.toml` `[words]`, `Progress`, `wiki/src/piety.md` |
| **K2** | **Offerings of coin and things**: the rows, the worth, the ease, unwanted things left | K1's order of steps | `content/piety.rs`, a new `world/faith/sacrifice.rs`, `data/piety.toml`, the faith files, `xtask/src/wiki/` (the offerings table), `wiki/src/altars-forges-springs.md` |
| **K3** | **Corpses, the living, and offences**: the `corpse` and `living` rows, the spoiled offering, the wrath roll | K2, and T2's wrath table | `world/faith/sacrifice.rs`, `world/faith/wrath.rs`, the faith files, the wiki's table |

Tests: the order of §2.1 (an offering beats an ailment, an ailment beats worship); each row
key matching and a faith's row over its side's; the worth of coin, a stack, a corpse, a living
creature; piety stopped at 1000 and strain at 0; unwanted, unique, and quest things left; a
spoiled offering buying nothing, adding the gravest strain once, rolling once in the tier the
strain gives; worship at 99, at 100, twice in a day, and below 0; nothing taken at the other
side's or an old altar; the Big Ones at both sides' altars; save and replay. No golden.
