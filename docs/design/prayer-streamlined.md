# Ascmearc — Prayer, streamlined: piety pays for prayer

Design written against `origin/main` at 54544f85a (version 0.23.1), with PR #2194 (prayer S5) and
the draft `docs/design/defile.md` (PR #2198) read. Nothing here is implemented.

**The owner's brief** (2026-11-29, binding): "praying is too fucking complicated. the design needs
to be streamlined. also you said praying will cost a point of piety... perhaps it should be much
more? who gives a fuck if you lose 1 out of 10k?"

**What this document supersedes.** Where it and an older design disagree, this one stands:

- `docs/design/prayer.md`: §4.3 (the strain, the fizzle, the lock), §5.2's `[hearing]` table,
  §7.1–§7.2 (home and own percents, the stranger customs), §8.1 (the rite's targets), and the
  matching rows of §10.3 and §13. The faith on the character, the one Pray, the uses and tiers,
  the faces and their words, the three kinds of altar, the gamble, shrines, and temples stand.
- `docs/design/piety.md`: §3.1–§3.2 (the scale and the bands' numbers), §4.4 (waning and
  scorn), §4.5–§4.8 (the 1-point cost, pilgrimage, offerings, the modifiers), §5.1 (favour's
  worth, the floor), §5.3–§5.4 (anger, the standing at shrines and temples), §7 (each god's own
  rates, costs, hearing), and slices **P2, P3, P4**. The deeds, the base tables by side, each
  faith's own deeds, the kills by tag, and the words stand.
- `docs/design/defile.md` (draft, PR #2198): all of it. §8 here is the rite's whole design.

Two things the owner said on 2026-11-27 are **reversed** here, on the brief above, and D1 and D2
ask for that plainly: "We want the strain to be a lid on spamming prayer even with max piety"
(the strain is gone; the price and a ceiling are the lid), and "piety should have way bigger
range, like -100k to 100k" (the scale is −200 to 200).

## Contents

1. What the player sees and decides
2. The rules, with every number
3. Kept, changed, cut
4. Owner decisions with defaults
5. Migration

## 1. What the player sees and decides

This section is the whole game as a player needs it.

**Your god keeps an opinion of you.** You never see a number. Your character screen shows one
word: Favoured, Heard, Unheard, or Shunned. You feel it when the word changes.

**Praying spends that opinion.** Pray when something ails you. If your god hears you, the
prayer is answered, always: there is no luck in it. Every answered prayer costs you some of your
god's regard, and it is a real bite. A priest can lean on their god about twice before it stops
answering; anyone else, once. Then you wait, a day or two, or you earn it back.

**Deeds earn it.** Each god likes some things and hates others. Do what yours likes and you can
bank regard for the bad days. Do what it hates and it goes quiet sooner.

**Unheard means silence.** Your god does not answer until its regard has mended. Every dawn
mends a little.

**Altars change the price.**

- An altar of **your side** (hallowed for the goodly faiths, unhallowed for the wicked ones):
  your prayer costs half.
- An altar of **the other side** still answers you, even when your own god is silent. Your own
  god minds a great deal: it costs double. This is the quick way to be Shunned.
- An **old altar** belongs to no living god. Praying there is a gamble, as it always was: a
  boon, nothing, or a bane, and the altar may go dead. It asks nothing of your god.

**Shunned means your god has turned away.** It strikes you once as it turns. No altar of either
side answers you until the dawns have brought you back. The old altars still take your bet.

**A priest can give an altar to their god** (Consecrate for the goodly, Defile for the wicked).
A dead altar wakes for free. An altar of your own side becomes your church's for free. An old
altar that still answers can be taken, and what lived there hurts you once for it. An altar of
the other side can be attempted: it may fail, and that god hurts you either way.

What the player decides: pray now or save it; walk back to my altar or pay full price here; take
the wrong god's help and anger my own; gamble at the old stone, or take it for my god.

## 2. The rules, with every number

Every number is data (`assets/data/prayer.toml`, `assets/data/piety.toml`), hidden in the game,
and stated exactly in the wiki.

### 2.1 Piety

One score with your own god, **−200 to 200**. Four words, each a hundred points wide:

| Standing | Piety | What it means |
|---|---:|---|
| Favoured | 100 to 200 | answered; a deep purse |
| Heard | 0 to 99 | answered |
| Unheard | −100 to −1 | your god is silent |
| Shunned | −200 to −101 | nothing answers at any living altar either |

Favoured has no rule of its own. It tells the player they have plenty banked. Only two lines
carry rules: **0** (answered or not) and **−100** (shunned).

**Where it rests and starts**, by class, as built: 0, a priest 20, a paladin 40.

**It moves three ways, and no other:**

1. **Deeds**: the tables as built (each side's base, each faith's own, kills by tag). Worths
   are unchanged: 1 to 10 for most, up to 40 for the gravest sins.
2. **The dawn** (06:00): a score below its rest **mends 20**; a score above it **fades 2**;
   never past the rest. The same for every god.
3. **Prayer** (§2.2).

The score is clamped at both ends. The ceiling is the lid on hoarding: at most ten of a priest's
prayers, or five of anyone else's, can ever be banked above nothing.

### 2.2 The prayer

Pray is the same ability, with the same uses, tiers, titles, answers, faces, twists, and words
as built. What changes is the gate and the price.

1. Refused free, as built: no faith, a god that answers no one, nothing ails you that you can
   pray for, a status that blocks praying.
2. **Not heard**: piety below 0 (or, at an altar, the place's rule below). A cast's time, the
   `unheard` line, nothing else.
3. **Heard: answered, always.** No draw. Then piety falls by the price.

**The price** is the prayer's cost times the place:

| What you hold | Cost |
|---|---:|
| the laity's prayer (Bede, Mutter) | 40 |
| the priest's Orison and everything above it | 20 |

| Where you pray | Price | Who answers | Answered when |
|---|---:|---|---|
| anywhere | cost × 1 | your god | piety 0 or more |
| an altar of your side | cost × ½ | your god | piety 0 or more |
| an altar of the other side | cost × 2 | that altar's power, in its face, with its twists | not Shunned (−100 or more) |
| an old altar | nothing | the gamble (§2.4) | always |

The lowest cost held wins, as the lowest strain does today. One prayer is one price, whatever it
answers: Miracle costs what Orison costs. The price is taken whole even if it takes the score
below 0: the prayer that empties the purse is still answered, and the next is not.

**What that plays like**, with no deeds at all:

| Character | Rests at | Prayers before silence | Then |
|---|---:|---:|---|
| a warrior (cost 40) | 0 | 1 | one every two days |
| a paladin (cost 40) | 40 | 2 | one every two days |
| a priest (cost 20) | 20 | 2 | one a day |
| a priest at an altar of their side (10) | 20 | 3 | two a day |
| a priest just Favoured (100) | | 6 | |

At an altar of the other side a priest pays 40 and a warrior 80: from rest, a priest is Shunned
on the fourth such prayer, a warrior on the second.

**Communion with the dark** (the dark priest's talent, built): standing in a cursed, draining,
or haunted place counts as standing at an altar of your side. Half price. It was "no strain".

**A faith with no side** (the Big Ones, heard only at altars): every hallowed and unhallowed
altar is plain price for them, never half, never double. They rest at 0 and have no deeds; the
dawn is their only income. The Frogs Beyond are never answered, as built.

### 2.3 Shunned

Crossing from −100 to −101 or below:

- **Your god strikes once**: its `fall` line, then one bane, drawn as the stranger's bane is
  drawn today (`world/faith/altar.rs::altar_bane`: the gamble table's bane outcomes, minor or
  moderate, never one that bursts or changes the altar), befalling you where you stand. One
  draw, keyed `piety/strike/<n>`. Climbing back and falling again strikes again.
- **While Shunned no hallowed or unhallowed altar answers you**, your side's or the other's.
  Old altars still gamble.

Nothing else reads the standing: not shrines, not temples, not the rites, not quests or shops.
The dawn mends 20 a day from the very bottom, so the longest silence in the game is ten days and
nothing is for ever. Nothing the victory needs is behind a prayer.

### 2.4 The old altar

Unchanged from what is built (`data/outcomes/dead_altar.toml`): a minute, one draw of boon 35,
nothing 30, bane 35, the altar spent half the time, open to anyone of any faith or none, at any
standing. It costs no piety and moves none. It is the one gamble in prayer.

### 2.5 Alignment

A prayer answered at the other side's altar is still the alignment deed it is today
(`alignment.toml`: `prayed_good` +5 at a hallowed altar, `prayed_evil` −10 at an unhallowed
one). Alignment enters piety through the deed tables only (a goodly god already counts murder,
theft, and profane meals). The dawn's scorn is gone: a god judges what you do.

### 2.6 The rite: Consecrate and Defile

One rite with two names. **Consecrate** (built; the priest at 9, the paladin at 12; a goodly
faith) and **Defile** (new; the priest at 9, listed only for a priest of a wicked faith; Finnish
Häpäise). Both cost what Consecrate costs: 15 mana and a minute, interruptible. Consecrate still
lifts an unholy room or level first. Defile makes no place unholy: altars only.

The altar on or beside the priest decides what the rite is:

| The altar | The rite | The price beyond mana and time |
|---|---|---|
| spent | wakes it for your church | nothing |
| living, of your side (another church's, or unnamed) | becomes your church's | nothing; no deed either |
| old, still answering | taken for your church | **one bane**, drawn as in §2.3: what lived there answers once |
| living, of the other side | **an attempt: 50 %** | **one bane, win or lose**; lost, the altar stands and may be tried again |
| a church's home altar | refused free | |
| already your church's | refused free | |

An altar taken is a living altar of your side, named for your church, with its glow. Taking a
spent altar, an old one, or the other side's is the deed #2194 adds (`dedicated_holy` /
`dedicated_dark`: the side's base +8, alignment ±20); a lost attempt is no deed. The two priced
rows ask first, in words, through the one confirmation dialog ("Something old still listens
here. It will not go quietly." / "This altar has a god, and it is not yours."). The attempt is
one draw keyed `rite/turn/<x>,<y>`; the standing weights nothing.

There is no grudge, no new status, no second kind of taken altar, and no odds table.

### 2.7 Two items

The two uniques that touch the strain are re-pointed at piety, by hand, as uniques are:

- **Scrift** (Shrive): a blow that hits earns **1** piety, a critical **3**, a blow that kills
  one of the undead or a fiend **10**. (It took 40, 120, and all of the strain.)
- **Swīge**: its wearer's dawn mends twice as much (`piety_mend = 200`: 40 a day). (Its strain
  passed twice as fast.)

### 2.8 What the game shows

Never a number. As built: the `Standing` row, a note when the word changes ("You feel your god's
regard cool."), and the clause on Pray's description while not heard. One addition: beside an
altar, Pray's description says in words what a prayer there is ("Your god is near here." /
"This is not your god's altar. It would answer you, and yours would know."). The laity's line
"Pray too often and nothing answers a while" and Orison's "half as much" stay true as written.

The wiki states everything in §2 exactly, in three small tables: the standings, the costs, the
places.

## 3. Kept, changed, cut

### 3.1 Kept as built

| What | Where |
|---|---|
| The faith on the character, the faces, each faith's words | `content/faith.rs`, `data/faiths/` |
| One Pray, the uses in priority order, tiers and titles, answers, Miracle's `all`, the dark face's twists | `world/faith/pray.rs`, `dark_face.rs`, `data/prayer.toml` `[[use]]`, the priest's talents |
| The free refusal; an unheard prayer takes a cast's time | `world/faith/pray.rs` |
| The four standings, their words per faith, the band notes, the `Standing` row | `content/piety.rs`, `world/faith/piety.rs`, `ui/character_screen.rs` |
| Deeds: one vocabulary, a base table per side, a faith's own keys over it, kills by tag and under a status | `piety.rs`, `data/piety.toml` `[side.*]`, `[faith.piety]` |
| Rests by class (0, 20, 40) | `classes/03-priest.toml`, `06-paladin.toml` |
| Three kinds of altar, the record, the glows, where altars come from | `content/altar.rs`, `data/altars.toml`, mapgen |
| The old altar's gamble and spent altars | `world/fixtures/pray.rs`, `data/outcomes/dead_altar.toml` |
| Shrines by side (#2194), temples by faith (prayer S6, not started, goes ahead unchanged) | `world/fixtures/shrine.rs`, `world/people/talk.rs` |
| The Frogs Beyond never answered; the Big Ones only at altars | `data/faiths/120`, `130` |
| The god's gift: still a placeholder, nothing built | |

### 3.2 Changed

| What | From | To | Files |
|---|---|---|---|
| The scale | −100 000 to 100 000 | −200 to 200 | `piety.rs` (`LIMIT`), `content/piety.rs` (load checks) |
| The bands | 100, −49, −199 | 100, 0, −100 | `data/piety.toml` `[[band]]` |
| The dawn | wane 2 both ways | mend 20 from below, fade 2 from above | `data/piety.toml`, `world/faith/piety.rs::piety_dawn` |
| What a prayer costs | strain 200 / 100 | piety 40 / 20 | `data/prayer.toml` `[laity]`, `talents/orison.toml`; the talent effect's `strain` field becomes `cost` (`content/talent.rs`, `talent/faith.rs`) |
| What gates a prayer | a fizzle chance by strain, and the standing's row | piety 0 or more | `world/faith/pray.rs::pray_to`, `standing.rs` |
| An altar of your side | home 0 %, own 50 % of strain | half price, one relation | `data/prayer.toml` `[altar]` → `[place] own = 50, other = 200`; `content/altar.rs::Relation` (`Home` folds into `Own`; `Altar::home` stays for §2.6 and temples) |
| An altar of the other side | cold, hears, or bane, by church and by kind | answers at double, while not Shunned | `world/faith/altar.rs::pray_at_altar` |
| Shunned at your own altars | treated as a stranger with `cold` | nothing answers at any living altar | `world/faith/altar.rs` |
| Communion with the dark | no strain in an unholy place | half price there | `world/faith/dark_face.rs::communing_here`'s reader |
| The rite's altar target (#2194) | old or spent | §2.6's table, for both rites | `world/classes/consecrate.rs` |
| Scrift, Swīge | strain off, strain pace | piety earned, dawn mend | `data/uniques/scrift.toml`, `swige.toml`, `world/combat/shrive.rs`, `content/unique.rs` (`strain_decay` → `piety_mend`) |
| The `stranger` line of each face | said when unheard or before a bane | said as the other side's altar answers | `data/prayer.toml` `[words]`, `assets/lang/` |
| Wiki | Strain, fizzle tables; piety's time and band tables | the three tables of §2.8; the two tested examples in `wiki/src/piety.md` rewritten | `wiki/src/prayer.md`, `piety.md`, `altars-forges-springs.md`, `xtask/src/wiki/prayer.rs`, `piety.rs`, `altars.rs` |
| Docs | | each slice edits its facts' homes | `docs/dev/prayer.md`, `faith.md`, `piety.md`, `special-rooms.md`, `spec/12-character.md` |

### 3.3 Cut

Built, and removed:

| What goes | Files and modules |
|---|---|
| The strain, its decay, the fizzle chance and its draw, the fizzle lock | `world/faith/pray.rs` (`Strain`, `Progress::prayer`, the stream `orison/fizzle/player`), `data/prayer.toml` (`strain`, `decay`, `fizzle_per_100`), each face's and faith's `fizzle` line |
| The strain's item hooks | `World::ease_strain`, `keep_strain_pace`, `strain_pace`, `Strain::pace` (`world/faith/pray.rs`; the call in `run_turn`) |
| The hearing table (favoured 50, heard 100) | `content/prayer.rs` (`HearingRules`, `HearingRow`), `World::hearing`, `data/prayer.toml` `[hearing]` |
| Home versus own percents, and a faith's own altar percents | `content/prayer.rs::AltarStrain`, `FaithDef::altar`, `Content::altar_strain` |
| Stranger customs, per church and per kind | `content/faith.rs::Stranger`, `FaithDef::stranger`, `AltarKind::stranger`, the `stranger` field of the faith files and of `data/altars.toml`, each faith's own `stranger` line |
| The dawn's scorn | `data/piety.toml` `scorn`, `PietyRules::scorn_floor`, its branch in `piety_dawn` |
| Each god's own waning | `[faith.piety] wane` in the faith files, `FaithPiety::wane` |
| Piety for praying at another side's altar, and the Dark's memory of strangers | the keys `prayed_holy`, `prayed_dark`, `stranger_prayed` in `piety.toml` and `060-dark.toml`, their hook in `world/faith/altar.rs` (the alignment deed stays) |
| Wiki tables | `prayer-strain`, `prayer-fizzle` (`xtask/src/wiki/prayer.rs`) |

Designed, never built, and dropped:

| What goes | Designed in |
|---|---|
| The 1-point prayer cost that stops at the resting value | piety §4.5 |
| Favour's worth (one more answer), the strain floor of 25, a faith's own `[faith.hearing]`, a faith's own `prayer_cost` | piety §5.1, §7 |
| Pilgrimage altars | piety §4.6 |
| Offerings and the Offer ability | piety §4.7 |
| `piety_percent` on Pious and on items, `Need::Standing` | piety §4.8 |
| Anger: four tables, three strike lines, a faith's own draws | piety §5.3 (one strike, from the table that exists, replaces it) |
| The shunned at shrines and at their own temple | piety §5.4 |
| Begrudged, the grudge on the gamble, the burst, the wrested altar at quarter strain | defile §6.3 |
| Odds by standing (85, 65, 35, 15) and 15 less at a named altar; the church's book on every attempt | defile §6.4 |
| The pilgrimage exception | defile §4.3 |

What a player no longer has to reason about: strain, decay, fizzle, lock, the laity's double
strain as a separate idea, standing percents, altar percents, three customs, scorn, each god's
own rates, price floors, anger tables, offerings, pilgrimages, grudges, wrested altars, odds
tables. What is left: one hidden number shown as a word, a price by place, and one gamble.

## 4. Owner decisions with defaults

| # | Question | Default |
|---|---|---|
| D1 | **Piety is the prayer currency**: the strain, its decay, the fizzle, and the lock go. This reverses "the strain stays the lid" (2026-11-27) | yes. The price is the lid, and the ceiling of 200 is the lid at full favour: a priest can never bank more than ten prayers. Alternative: keep a strain beside the price, which is today's complexity |
| D2 | **The scale: −200 to 200.** This reverses "−100k to 100k" (2026-11-27) | yes. A long empty scale and a currency do not go together: either the far range is spendable (unlimited prayer) or it needs a second ceiling, a rule only for it. Alternative: keep the type's range and add `ceiling = 200` that only a later, rarer kind of deed may pass; add it with the goal that needs it, not now |
| D3 | **The costs**: the laity 40, the priest's Orison 20 | as written. A priest at rest has two prayers and earns one a day; anyone else has one and earns one every two days. Today both are a matter of hours, so this is a large cut in how often prayer answers; these two numbers and D6's mend are the levers, and the slice that lands them runs the balance probe |
| D4 | **Answered at 0 or more, and the price may take you under** | as written: the last prayer is answered, and the player learns it by the note. Alternative: you must be able to afford it (a warrior at rest could then never pray) |
| D5 | **The bands** at 100, 0, −100; **Favoured is a gauge with no rule** | as written. Alternative: Favoured answers one more problem per prayer (one more part, and the dropped P2 had it) |
| D6 | **The dawn**: mend 20 from below, fade 2 from above, the same for every god; scorn gone | as written. Faiths differ in what pleases them and in their words, and in nothing else. Alternative: keep each god's own rates (the Howl's fast, the Reckoner's slow): flavour, at the price of a table the player must look up |
| D7 | **Rests**: 0, the priest 20, the paladin 40 | as built |
| D8 | **An altar of your side: half price; a home altar is one of them** | as written. Alternative: the home altar free, as it is free of strain today (it stands in a town, beside a temple that sells the same) |
| D9 | **An altar of the other side answers at double, until you are Shunned**; the customs by church go | as written: it is the temptation, and the fast road to Shunned. Alternative: it never answers (simplest, and nobody would pray there twice) |
| D10 | **Shunned**: one strike on the fall, and no living altar answers | as written. Alternative: no strike; the silence is the whole punishment |
| D11 | **The old altar's gamble**: untouched, free of piety, the one gamble | as built |
| D12 | **The rite's table** (§2.6) for both rites: spent free, your side free and no deed, old for one bane, the other side an attempt | as written. It keeps the owner's four directions of 2026-11-29 (unspent old altars with a hook; attempts on dedicated altars; own-side flips free; across sides risky) |
| D13 | **The attempt**: a flat 50 %, one bane win or lose | as written. Alternative: it always succeeds and the bane is the whole risk, which makes the old altar's row and this one the same row |
| D14 | **The old altar's hook**: one bane, and nothing that lasts | as written. A spent altar wakes free, so gambling an old altar dead and then waking it is the patient road, and it has its own price: the gamble's banes |
| D15 | **Never taken**: a church's home altar | as written; the pilgrimage exception goes with pilgrimages |
| D16 | **Defile**: the name, the priest at 9, a wicked faith only, listed only for one, Consecrate's cost, altars only | as the draft's D1–D4, D8, D9 |
| D17 | **Scrift and Swīge** re-pointed at piety (1 / 3 / 10 a blow; the mend doubled) | as written; the owner tunes uniques by hand |
| D18 | **Communion**: an unholy place is an altar of your side | as written |
| D19 | **Offerings, pilgrimages, `piety_percent`, the anger tables**: dropped, not deferred | dropped. If the owner wants one kept for later it is a line on #196 |
| D20 | **PR #2198** (the Defile draft) | closed unmerged; §2.6 and slice T4 replace it, and #2197 stays the rite's issue |

Open, not blocking: whether deeds should be worth more now that a prayer is worth twenty of the
smallest (default: leave the tables, tune after play); whether the Hearth's meal (+1, three a
day) outruns the fade of 2 as intended (default: yes, eating well is its creed); whether a
dark-face prayer's `twist_passed` (+3) should stay now that it refunds part of the prayer that
earned it (default: stay, it is 3 of 20).

## 5. Migration

**From today's `main`**: prayer S1–S4 and piety P1 are merged. **PR #2194 (S5) merges as it
is**; T4 widens its rite. Prayer **S6** (temples by faith) is untouched by this document and
goes ahead. Piety **P2, P3, P4** and Defile **F1–F4** are replaced by the slices below and are
not built.

One PR each, in order, each green and playable alone, each from `main` after the one before
merges. Each translates its English into `assets/lang/fi/`, runs `cargo xtask wiki`, and edits
its facts' homes.

| # | PR | Behaviour change | Touches |
|---|---|---|---|
| **T1** | **Piety re-scaled**: `LIMIT` 200, the bands at 100 / 0 / −100, the dawn's mend 20 and fade 2, scorn out, each god's own waning out | the words move sooner; a sin silences a god for a dawn or two, not for weeks; prayer is still strained | `piety.rs`, `content/piety.rs`, `world/faith/piety.rs`, `data/piety.toml`, the faith files' `wane`, `wiki/src/piety.md` and its two examples, `xtask/src/wiki/piety.rs`, `docs/dev/piety.md`, `spec/12-character.md` |
| **T2** | **Piety pays**: the strain, decay, fizzle, lock, and `[hearing]` out; `cost` on the laity and the talent; answered at 0 or more; the price taken; home folded into own at half; Communion at half; Scrift and Swīge | prayer is certain and dear | `world/faith/pray.rs`, `standing.rs`, `altar.rs`, `dark_face.rs`, `content/prayer.rs`, `content/talent.rs`, `talent/faith.rs`, `content/unique.rs`, `world/combat/shrive.rs`, `data/prayer.toml`, `talents/orison.toml`, the two uniques, the dumps (`progress`, JSON `prayer`), `wiki/src/prayer.md`, `xtask/src/wiki/prayer.rs`, `world/combat/balance_probe/tables.rs`, `docs/dev/prayer.md`, `faith.md`, `magic-items.md` |
| **T3** | **Altars by side, one rule**: the customs out; the other side's altar answers at double while not Shunned; Shunned's strike and silence; the piety keys for strangers' prayers out; Pray's words beside an altar | the wrong altar is a temptation with a price | `world/faith/altar.rs`, `world/faith/piety.rs` (the strike), `content/faith.rs`, `content/altar.rs`, `data/altars.toml`, the faith files' `stranger`, `data/piety.toml`, `perception/truth.rs`, `wiki/src/altars-forges-springs.md`, `xtask/src/wiki/altars.rs`, `docs/dev/faith.md` |
| **T4** | **The rite**: Defile (the talent, the priest's table, listed by faith), §2.6's table for both rites, the dialog, the attempt, the banes, the home altar refused | a wicked priest takes altars; an old or foreign altar has a price | `world/classes/consecrate.rs`, `talents/defile.toml` (new), `classes/03-priest.toml`, `ui/` (the dialog; a text snapshot), `wiki/src/altars-forges-springs.md`, `class-priest.md`, `docs/dev/faith.md`, `special-rooms.md`, `docs/design/README.md` |

T3 and T4 each need only T2 and may land in either order.

**Saves and determinism.** T2 removes `Progress::prayer` and the fizzle stream; T1 narrows what
`Piety` accepts (a saved score off the new scale does not load). Saves are pinned to the
version, so no shim: the version bump is the integrator's. Prayer away from the old altars draws
nothing after T2; T3 adds one keyed draw per fall into Shunned, T4 one per attempt and one per
bane. Replays that pray are re-created in the slice that moves them, and said so in its PR.

**Tests.** T1: the scale's clamp and `try_from`, the bands' edges, mend and fade never past the
rest, a faith file with `wane` refused. T2: answered at 0 and not at −1; the price by cost and
by place; the purse emptied by the answered prayer; no draw; the ceiling; Communion's half;
Scrift's and Swīge's numbers; save and replay. T3: double at the other side's altar in its face
with the alignment deed; answered while Unheard and refused while Shunned; one strike per fall,
never a bursting bane; the Big Ones at plain price. T4: each row of §2.6 for each rite, the
attempt's mirrored draws, the bane on both branches, no deed for an own-side flip or a lost
attempt, the home altar refused, the dialog's text snapshot. No golden: nothing new is drawn.
