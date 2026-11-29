# Ascmearc — Prayer, streamlined: piety pays for prayer

Design written against `origin/main` at 54544f85a (version 0.23.1), with PR #2194 (prayer S5) and
the draft `docs/design/defile.md` (PR #2198) read. Nothing here is implemented.

**The owner's brief** (2026-11-29, binding): "praying is too fucking complicated. the design needs
to be streamlined. also you said praying will cost a point of piety... perhaps it should be much
more? who gives a fuck if you lose 1 out of 10k?"

**The owner's answers to the first draft** (2026-11-29, binding; this revision is written to
them, and §4 marks each decision they settle):

> Strain stays as internal tracker, it should be repurposed to track if the god gets upset about
> the character "asking too much".
> For piety costs, we can assume normal piety pool is +-1000. The extremes are for "crowning"
> type of mechanisms. We can have costs like "10 or 5%, whichever is more" perhaps?
> Standing decides if answered.
> Praying at the other side's altar should be special. it's heresy and apostasy - big hit on
> piety with current god. this probably needs a special mechanic - perhaps it's a conversion
> mechanic?
> old altar gamble stays, it's not really connected to religion that much.
> The priest prayer talent table should be repurposed to general praying mechanic instead of
> levels, we should have bands of favour that determine what can be fixed. Also, add item
> identification and curse lifting (items - all cursed items drop to ground just like temple
> decursing).
> Remove those talents from [the priest], they get nothing in return for now.

On the conversion: "It happens only when player actively prayed on wrong altar. there is no
confirmation dialog."

On wrath: "we probably need some sort of divine wrath table, that gets rolled when: strain
causes god to be upset or praying on other gods altar. Like bad things can happen when you piss
of god. To convert, player needs to pray on the 'wrong altar' until their piety with old god
hits 0, and survive all the rolls from the table."

**Approved by the owner** (2026-11-29: "other than that, i approve") with three changes, all
written in: the prayer price is 50 or 5 % of current piety, whichever is more (one deed per
prayer was too cheap; deeds keep their worths); heresy costs 300 piety a prayer; and the rite
(Consecrate, Defile) has its one home in `docs/design/defile.md` (#2198), not here.

**Every religion number is data** (the owner, 2026-11-29: "I want all religion related numbers
in toml files, so they are easy to tweak and they are moddable."). Every number in this design
lives in a data file, `assets/data/prayer.toml`, `piety.toml`, `alignment.toml`,
`outcomes/divine_wrath.toml`, or the faith files (`data/faiths/`), and never as a constant in
code; §2 names the file for each. Code reads them and states none of its own.

**What this document supersedes.** Where it and an older design disagree, this one stands:

- `docs/design/prayer.md`: §4.3 (the fizzle and the lock; the strain stays, with a new job),
  the uses by the priest's level, §5.2's `[hearing]` table, §7.1–§7.2 (home and own percents,
  the stranger customs), and the matching rows of §10.3 and §13. The
  faith on the character, the one Pray, the uses and their answers, the faces and their words,
  the three kinds of altar, the gamble, shrines, and temples stand.
- `docs/design/priest.md`: the prayer rows of the level table (§2.9 here).
- `docs/design/piety.md`: §3.2 (the bands' numbers), §4.4 (waning and scorn), §4.5–§4.8 (the
  1-point cost, pilgrimage, offerings, the modifiers), §5.1 (favour's worth, the floor),
  §5.3–§5.4 (anger, the standing at shrines and temples), §7 (each god's own rates, costs,
  hearing), and slices **P2, P3, P4**. The scale's type, the deeds, the base tables by side,
  each faith's own deeds, the kills by tag, and the words stand.

It does not supersede `docs/design/defile.md` (draft, PR #2198): that is the one home of the rite.

**Amended by the owner** (2026-11-29, while T1 was built: "remove the entire mechanic"): **the
dawn moves no piety**, and there is **no resting value**. No mend from below, no fade from
above, no drift toward a class's rest. Piety moves only by deeds, prayer (T2), and heresy (T4).
A character still starts at a value (0; the class files' `piety`, the priest 20, the paladin
40), as plain data and not a target. The consequence, accepted: **without deeds, piety never
recovers**; a god that has gone silent stays silent until the player does what it likes (or
leaves it, §2.4). The places below that spoke of the dawn are rewritten to it.

## Contents

1. What the player sees and decides
2. The rules, with every number
3. Kept, changed, cut
4. Owner decisions with defaults
5. Migration

## 1. What the player sees and decides

This section is the whole game as a player needs it.

**Your god keeps an opinion of you.** You never see a number. Your character screen shows one
word. From worst to best: Shunned, Unheard, Heard, Favoured, Blessed, Exalted, Chosen. You feel
it when the word changes.

**Praying spends that opinion.** Pray when something ails you. If your god hears you, the
prayer is answered, always: there is no luck in it. Every answered prayer costs you some of your
god's regard. The more regard you have, the more a prayer takes.

**The word decides what a prayer can mend.** Anyone their god hears can pray their wounds
closed. The better your god thinks of you, the more it mends: hunger, sickness, and poison;
then hexes and holds, and cursed things you wear fall off you; then what was drained from you,
your mana, and the names of the things you carry; and for the Chosen, everything at once. Your
class does not matter. A priest prays as everyone does.

**Deeds earn it.** Each god likes some things and hates others. Do what yours likes and you
rise. Do what it hates and it goes quiet.

**Unheard means silence.** Your god does not answer until you have earned its regard back.
Time does not mend it: only deeds do.

**Do not ask too much.** A god tires of being asked again and again. Pray many times in a few
hours and the next prayer is still answered, but your god's wrath comes with it: something bad
happens to you, and the more you have pestered, the worse it is. Leave your god in peace a
while and it forgets.

**Altars.**

- An altar of **your side** (hallowed for the goodly faiths, unhallowed for the wicked ones):
  your prayer costs half.
- An altar of **the other side**: to pray there is to betray your god. Nobody asks whether you
  are sure. Every such prayer tears away a great piece of your god's regard, and its wrath
  falls on you each time. Keep praying there until nothing of its regard is left, live through
  it, and you belong to the altar's god, starting from nothing. The better your god thought of
  you, the longer and harder the road.
- An **old altar** belongs to no living god. Praying there is a gamble, as it always was: a
  boon, nothing, or a bane, and the altar may go dead. It has nothing to do with your god.

**Shunned is the deepest silence.** It is climbed out of like any other, only for longer.

**A priest's rite over an altar** (Consecrate, Defile) is designed in `docs/design/defile.md`
(#2198).

What the player decides: pray now or save it; pray again so soon and risk wrath; walk back to
my altar or pay full price here; leave my god for this one, quickly and dangerously or slowly;
gamble at the old stone or not.

## 2. The rules, with every number

Every number is data, in the file named beside it (the rule at the top), hidden in the game,
and stated exactly in the wiki.

### 2.1 Piety

One score with each god; the one with your own god is the one prayer reads.

**The scale.** The type keeps its range, −100 000 to 100 000 (`piety.rs::LIMIT`, as built).
**Play happens within −1000 to 1000**, the normal range (`piety.toml` `normal = 1000`, new): everything in
this document (deeds, prayer, heresy) stops at its ends. What lies beyond is kept for
a later, rarer kind of thing (the owner: "crowning"), which is not designed here.

**The standings**, seven bands across the normal range (`piety.toml` `[[band]]`):

| Standing | Piety | Answered | What it means |
|---|---:|---|---|
| Chosen | 650 to 1000 | yes | §2.3 |
| Exalted | 350 to 649 | yes | §2.3 |
| Blessed | 150 to 349 | yes | §2.3 |
| Favoured | 50 to 149 | yes | §2.3 |
| Heard | 0 to 49 | yes | §2.3 |
| Unheard | −250 to −1 | no | your god is silent |
| Shunned | −1000 to −251 | no | the same silence, a long way down |

The standing decides whether a prayer is answered (0 or more) and what it can mend (§2.3).
Nothing else reads it: not shrines, not temples, not the rites, not quests or shops. Shunned
has no rule of its own; it tells the player how deep the hole is. Nothing mends it with time
(the owner's amendment at the top): the way up is deeds, and nothing the victory needs is
behind a prayer.

**Where it starts**, by class, as built (the class files, `classes/03-priest.toml`,
`06-paladin.toml`): 0, a priest 20, a paladin 40. A start, not a rest: nothing pulls a score
back to it.

**It moves three ways, and no other:**

1. **Deeds**: the tables as built (`piety.toml` `[side.*]`, the faith files' `[faith.piety]`,
   kills by tag), with their worths unchanged: 1 to 10 for most, up to 40 for the gravest sins.
   A prayer is worth five good deeds, or fifty of the smallest.
2. **Prayer** (§2.2).
3. **Heresy** (§2.4).

The dawn moves nothing (the owner, 2026-11-29: the waning, the mending, and the scorn are all
gone). It is still a deed for a god that counts it (the Elder Light's `dawn_sky`).

### 2.2 The prayer

Pray is the same ability, with the same uses, answers, faces, twists, and words as built. What
changes is the gate, the price, and who holds which use.

1. Refused free, as built: no faith, a god that answers no one, a status that blocks praying,
   or nothing ails you that your standing can mend (§2.3).
2. **Not heard**: piety below 0. A cast's time, the `unheard` line, nothing else: no price, no
   strain.
3. **Heard: answered, always.** No draw. Then piety falls by the price, and the strain rises.

**The price: 50, or 5 % of your piety as the prayer finds it, whichever is more** (rounded
down; `prayer.toml` `price = { least = 50, percent = 5 }`). It is the same for everyone: a
priest pays what a warrior pays. 5 % of 1000 is 50, so within the normal range the price is
always 50; the percent matters only past 1000, which is reserved.

| Piety | Price |
|---:|---:|
| 0 to 1000 | 50 |

A prayer is answered only at 0 or more, so the 5 % is never of a negative number. The price is
taken whole even when it takes the score below 0: the prayer that empties the purse is still
answered, and the next is not. One prayer is one price, whatever it mends.

**The place** changes the price (`prayer.toml` `[place] own = 50`, the percent paid):

| Where you pray | Price | Who answers |
|---|---:|---|
| anywhere | the price | your god |
| a living altar of your side (your church's, another church's of your side, or unnamed) | half (rounded up): 25 | your god |
| a living altar of the other side | heresy (§2.4) | |
| an old altar | nothing | the gamble (§2.7) |

**The strain: asking too much.** The strain stays as built in shape: one hidden number on the
character, raised by prayer, passing with time (`world/faith/pray.rs::Strain`; its numbers in
`prayer.toml`: `strain`, `decay`, `patience`). Its job
changes. It no longer makes a prayer fizzle and never locks prayer; it tells whether the god is
tired of being asked.

- Every answered prayer adds **100** strain, for everyone, anywhere.
- A point passes every **5 minutes** (100 in 8 hours 20 minutes). It was every minute.
- A prayer that finds the strain **above 200** asks too much: it is answered at its usual
  price, it adds its 100 like any other, and then **the god's wrath is rolled** (§2.5).

So three prayers in a row are fine, and the fourth brings wrath; after that the god bears
about one prayer every eight hours, three a day (few have the piety for that many). While the strain is above 200, Pray's
description says so in words ("Your god has heard much from you of late."), so the player is
warned and never shown a number. An unheard prayer adds no strain and rolls nothing.

**What that plays like**, with no deeds at all:

| Character | Starts at | Prayers in hand at the start | Then |
|---|---:|---:|---|
| a warrior | 0 | 1 (to −50) | none until deeds bring them back to 0 (two at an altar of your side: 0, −25) |
| a priest | 20 | 1 (to −30) | the same |
| a paladin | 40 | 1 (to −10) | the same |
| anyone newly Favoured (50) | | 2 | |
| anyone at 1000 | | 21, 50 each; three in a row are fine, a fourth at once brings wrath | |

**Communion with the dark** (the dark priest's talent, built): standing in a cursed, draining,
or haunted place counts as standing at an altar of your side. Half price. It was "no strain".

**A faith with no side** (the Big Ones, heard only at altars): every hallowed and unhallowed
altar is plain price for them, never half, never heresy. They start at 0 and have no deeds,
so they have one prayer in hand and no way to earn another. The Frogs Beyond are never answered, as built.

The time a prayer takes and an unheard prayer's cast time stay in `prayer.toml`, as built.

### 2.3 What a prayer mends: the bands of favour

One table for everyone with a faith (`prayer.toml` `[[favour]]`: each answered standing's
`uses`, `answers`, `all`, `title`). It replaces the laity's prayer and the priest's eight
prayer talents (§2.9). The standing the prayer **finds** decides:

| Standing | A prayer can mend | Answers in one prayer | The prayer's name (holy / dark) |
|---|---|---:|---|
| Heard | wounds | 1 | Bede / Mutter |
| Favoured | and hunger, disease, poison | 1 | Orison / Whisper |
| Blessed | and release (hexes, holds, webs), **curses** | 1 | Prayer / Invocation |
| Exalted | and restoration (what sickness and the dead took), mana, **identification** | 2 | Litany / Rite |
| Chosen | everything | all that ails you, at once | Miracle / Miracle |

Each use does what it does today (`data/prayer.toml` `[[use]]`, `world/faith/pray.rs`), with
the dark face's twists as built. As today, a prayer answers the first things that ail you in
the uses' order, as many as the band's answers. The order, with the two new uses last:
disease, poison, wounds, release, mana, hunger, restoration, curses, identification. Last, so
that a prayer in a fight never drops your sword in place of closing your wounds.

**Two new uses:**

- **Curses** (`curse`). Ails you while a cursed thing you wear or wield holds you
  (`World::cursed_worn` above 0). The answer is the temple's decursing, the same code
  (`World::decurse`, `world/items/curse.rs`, what `ServiceKind::Decurse` does): every bound
  thing you wear or wield comes off and falls at your feet, each said, still cursed. The pack
  is never touched, as at the temple. Holy "What bound you lets go."; dark "What bound you lets
  go, unwilling."
- **Identification** (`identify`). Ails you while you carry anything you do not fully know
  (`World::unidentified` not empty). The answer is the temple's identify, the same code
  (`ServiceKind::Identify`: every such stack through `World::identify`): **everything you
  carry**, each saying what it turned out to be. Holy "You see what you carry for what it is.";
  dark "The dark tells you what you carry."

Neither has a twist. The temples keep selling both for gold: the temple is the road for those
their god thinks little of.

### 2.4 Heresy: the other side's altar

Praying at a living altar of the other side (a goodly faith's follower at an unhallowed altar,
a wicked one's at a hallowed altar) is heresy. **There is no question and no dialog**: the
prayer is the act. Whatever your standing, and whether or not anything ails you, it takes a
minute (`prayer.toml`, the prayer's time) and then, in this order:

1. **Your god's regard is torn**: your score with it falls by **300** (`piety.toml`
   `heresy = 300`), but not below 0 (a
   score already at 0 or below stays where it is).
2. **The strain rises by 200** (`prayer.toml` `heresy_strain = 200`): nothing pesters a god like this.
3. **The alignment deed** it is today (`alignment.toml`: `prayed_good` +5 at a hallowed altar,
   `prayed_evil` −10 at an unhallowed one).
4. **Your god's wrath is rolled** (§2.5), every time. It may kill you; a heretic who dies of
   it is not converted.
5. **Apostasy: if your score with your god is now 0 or below, and you live, you are
   converted**, provided the altar's god can have you: the altar is named for a church, and
   your race and class may hold that faith, by the rules creation uses (a paladin's class
   holds only goodly faiths, so a paladin is never converted). Your faith **is** that
   church's from this moment: its `taken` line is said ("You are the Weaver's now."), and your
   score with it is whatever it was, 0 for a god you never served: Heard.
6. Otherwise (regard still left; or an unnamed altar or a faith you cannot hold): the altar's
   `stranger` line, and you are still your own god's.

Nothing is mended by a heretic's prayer and no price is taken beyond the 300.

**Conversion is by attrition.** Nothing converts before the old god's regard is gone, and
every step is a roll of its wrath:

| Your score with your god | Heretic prayers to convert | Wrath rolls to survive |
|---:|---:|---:|
| 0 or below (Unheard, Shunned) | 1 | 1 |
| 1 to 300 (a priest at the start, 20) | 1 | 1 |
| 301 to 600 | 2 | 2 |
| 650 (newly Chosen) | 3 | 3 |
| 1000 | 4 | 4 |

Most characters convert in one prayer; at 1000 it takes four.

The wrath's tier follows the strain (§2.5), and each heretic prayer adds 200 of it: two in a
row are minor, the third is moderate, the fourth is great. A heretic in a hurry
meets the worst of the table; one who waits most of a day between prayers (200 strain passes
in 16 hours 40 minutes) meets only the least. The Unheard and the Shunned have nothing left to
lose and cross with one prayer and one roll: heresy is always a way out of silence.

What follows without further rules:

- **Your old god's score stays** on the character where it ended (0, or the negative number
  you left it at), and does not mend. Going back is the same road in the other direction:
  heretic prayers at the other side's altar until the new god's regard is gone, a roll each.
- **Deeds follow the faith**: the new god's table judges you from now on (only your own
  faith notices deeds, as built). The standing shown is the new god's.
- **Alignment** moves only by the deed in step 3, once per heretic prayer; conversion itself
  adds nothing to it.
- **A priest stays a priest.** Their spells are their own, and Communion works only under a dark
  faith, as built. What crossing does to the rite is `docs/design/defile.md`'s.
- **Altars of your own side never convert**: another church's altar of your side is your
  god's ground too (half price), and there is no way to move between churches of one side.
- **The warning is in words, before the act**: beside such an altar, Pray's description says
  "This is not your god's altar. To pray here is to forsake your god." That is a description,
  not a prompt.

### 2.5 Divine wrath

One table, `assets/data/outcomes/divine_wrath.toml`, an outcome table like the old altar's
(`content/outcome.rs`: the same fields, the same effects, befalling through `World::befall`).
It is **the one source of divine punishment**: whatever angers a god in the game rolls this
table, and nothing punishes in a god's name any other way. Its triggers today:

1. **Asking too much**: an answered prayer that found the strain above 200 (§2.2).
2. **Heresy**: every prayer at a living altar of the other side (§2.4).
3. **The rite** (`docs/design/defile.md`, #2198): an unspent old altar taken, and an attempt
   on a living altar of the other side, win or lose.

The list is open: any later design that punishes in a god's name rolls this table, and adds
its trigger here.

The god whose wrath it is, is the god you held when you prayed. Its face's `wrath` line is
said ("You have asked too much." / "Your god sees where you kneel."), then one outcome befalls
you where you stand.

**The strain picks the tier** (`prayer.toml` `[wrath] moderate = 401, great = 601`): it is how
angry the god is. Read after the prayer has added its
own (100, or heresy's 200):

| Strain after the prayer | Tier | Reached by |
|---:|---|---|
| up to 400 | minor | the fourth prayer in a row; the first and second heretic prayers |
| 401 to 600 | moderate | the fifth and sixth prayers in a row; the third heretic prayer |
| above 600 | great | the seventh prayer in a row; the fourth heretic prayer |

Within the tier, one draw by weight. Every row reuses an effect the gamble's banes already
have (`data/outcomes/dead_altar.toml`); the words are the wrath's own. Nothing in it touches an
altar (no `explode`, no `becomes`), and there is no "nothing" row: wrath always lands.

| Tier | Outcome | Weight | Effect |
|---|---|---:|---|
| minor | scorched | 20 | `burn` 2d6 fire |
| minor | sapped | 15 | `drain` 2d4 |
| minor | hungry | 15 | `hunger` −1 |
| minor | sluggish | 15 | status `sluggish` |
| minor | ill-wished | 15 | status `ill_wished` |
| minor | snuffed | 10 | `snuff` |
| minor | muddled | 10 | `forget` |
| moderate | smitten | 20 | `smite` 4d10 electricity |
| moderate | sickened | 20 | `disease` |
| moderate | withered | 20 | `wither` 1d3 |
| moderate | hexed | 15 | status `ill_wished`, 3 degrees |
| moderate | tithe | 10 | `tithe` |
| moderate | hunted | 15 | `summon`, danger 4 |
| great | struck down | 30 | `smite` 8d10 electricity |
| great | forsaken | 25 | `flaw` |
| great | unmade | 15 | `levels` −1 |
| great | damned | 30 | `summon`, danger 3, 2d4 of them |

The draws are keyed and deterministic: `wrath/weary/<n>` for the first trigger and
`wrath/heresy/<n>` for the second, `<n>` the count of wrath rolls so far in the run (saved on
`Progress`). The weights, dice, and dangers are all in `divine_wrath.toml`: a first proposal,
tuned there.

This is the whole of a god's anger. There is no strike on falling to Shunned, no dearer price
for the tired god, and no anger table by standing.

### 2.6 The rite

The rite (Consecrate, Defile): `docs/design/defile.md` (#2198), its one home. It is not a
prayer, so nothing in this document applies to it.

### 2.7 The old altar

Unchanged from what is built (`data/outcomes/dead_altar.toml`, every number in it): a minute, one draw of boon 35,
nothing 30, bane 35, the altar spent half the time, open to anyone of any faith or none, at any
standing. It costs no piety, moves none, adds no strain, and is never heresy. It is the one
gamble, and it is not religion.

### 2.8 Two items

Both uniques touch the strain, the strain stays, and so **both stay exactly as built**, their numbers in their files (`data/uniques/scrift.toml`,
`swige.toml`):
**Scrift** (Shrive: a blow that hits takes 40 off the strain, a critical 120, a kill of one of
the undead or a fiend all of it) and **Swīge** (its wearer's strain passes twice as fast). Under
the new rule they let their bearer ask more often before the god tires, and soften its wrath.

### 2.9 The priest

The priest's eight prayer talents go, and **the priest gets nothing in return for now** (the
owner). Their uses are everyone's by standing (§2.3).

| Level | Talent that goes | File | What it held |
|---:|---|---|---|
| 1 | Orison | `talents/orison.toml` | wounds, at half the laity's strain |
| 6 | Daily bread | `talents/daily_bread.toml` | hunger; and `purify` (rotten food is safe), which goes with it |
| 12 | Prayer | `talents/prayer_of_cleansing.toml` | disease, poison |
| 18 | Prayer of release | `talents/prayer_of_release.toml` | release |
| 25 | Litany | `talents/litany_of_restoring.toml` | restoration |
| 32 | Litany of the mind | `talents/litany_of_the_mind.toml` | mana |
| 40 | Benediction | `talents/benediction.toml` | two answers |
| 60 | Miracle | `talents/miracle.toml` | all |

The same eight rows leave `abilities` in `classes/03-priest.toml`. With them go the `prayer`
talent effect (`content/talent.rs`, `talent/faith.rs`), which nothing else uses, and
`prayer.toml`'s `[laity]`, which is no longer a special case: the Heard row is everyone's.

**What is left of the priest's faith**: the start of 20 (a prayer's head start, nothing
more); Consecrate as built (the rite: #2198); Communion with the dark
at 9 (§2.2); and the spells, untouched: Mend, Blessing, Cure wounds, Renewal, Silence, Rebuke,
Benison, Sanctuary. The paladin held none of the eight and changes only as everyone does.

### 2.10 What the game shows

Never a number. As built: the `Standing` row (now one of seven words), a note when the word
changes ("You feel your god's regard cool."), and the clause on Pray's description while not
heard. New, all in words: Pray's name and description follow the standing (§2.3: what it can
mend now); the clause while the god is tired (§2.2); beside an altar, what a prayer there is
("Your god is near here." / §2.4's warning). A faith may say the three new standings its own
way (`[faith.piety.words]`), as it may the four built.

The wiki states everything in §2 exactly: the standings and what each mends, the price, the
strain, the places, heresy, and the wrath table (generated from its data).

## 3. Kept, changed, cut

### 3.1 Kept as built

| What | Where |
|---|---|
| The faith on the character, the faces, each faith's words | `content/faith.rs`, `data/faiths/` |
| One Pray, the uses in priority order and what each does, the dark face's twists | `world/faith/pray.rs`, `dark_face.rs`, `data/prayer.toml` `[[use]]` |
| The free refusal; an unheard prayer takes a cast's time | `world/faith/pray.rs` |
| The strain as a hidden number on the character, raised by prayer and passing with time, its pace | `world/faith/pray.rs` (`Strain`, `Progress::prayer`, `keep_strain_pace`, `strain_pace`, `ease_strain`), `data/prayer.toml` `strain`, `decay` |
| Scrift and Swīge | `data/uniques/scrift.toml`, `swige.toml`, `world/combat/shrive.rs`, `content/unique.rs` (`strain_decay`) |
| The scale's type and its far ends | `piety.rs` (`LIMIT = 100_000`) |
| A score per faith, the band notes, the `Standing` row, each faith's words for a standing | `Progress::piety`, `world/faith/piety.rs`, `ui/character_screen.rs` |
| Deeds: one vocabulary, a base table per side, a faith's own keys over it, kills by tag and under a status, every worth | `piety.rs`, `data/piety.toml` `[side.*]`, `[faith.piety]` |
| Starts by class (0, 20, 40), no longer rests | `classes/03-priest.toml`, `06-paladin.toml` |
| Three kinds of altar, the record, the glows, where altars come from | `content/altar.rs`, `data/altars.toml`, mapgen |
| The old altar's gamble and spent altars | `world/fixtures/pray.rs`, `data/outcomes/dead_altar.toml` |
| The temple's decursing and identifying, now also prayer's answers | `World::decurse`, `World::cursed_worn` (`world/items/curse.rs`), `World::unidentified`, `World::identify` (`world/people/service.rs`, `world/items/loot.rs`) |
| The priest's spells, Communion | `classes/03-priest.toml` |
| Shrines by side (#2194), temples by faith (prayer S6, not started, goes ahead unchanged) | `world/fixtures/shrine.rs`, `world/people/talk.rs` |
| The Frogs Beyond never answered; the Big Ones only at altars | `data/faiths/120`, `130` |
| The god's gift: still a placeholder, nothing built | |

### 3.2 Changed

| What | From | To | Files |
|---|---|---|---|
| Where play happens on the scale | everywhere, near 0 | within −1000 to 1000 (`normal`); beyond is reserved | `data/piety.toml`, `content/piety.rs`, `world/faith/piety.rs` (every move in this design clamps to it) |
| The standings | four: 100, −49, −199 | seven: 650, 350, 150, 50, 0, −250 | `data/piety.toml` `[[band]]`, the `Standing` enum and its readers, `assets/lang/` |
| The dawn | wane 2 both ways | moves nothing (the owner's amendment) | `data/piety.toml` (`wane` out), `world/faith/piety.rs` (`piety_dawn` out) |
| What a prayer costs | strain 200 / 100 | piety: 50 or 5 %, whichever is more; the same for all | `data/prayer.toml` (`price = { least = 50, percent = 5 }`), `world/faith/pray.rs::pray_to` |
| What gates a prayer | a fizzle chance by strain, and the standing's row | the standing: piety 0 or more | `world/faith/pray.rs::pray_to`, `standing.rs` |
| What the strain does | fizzles and locks | above 200 the answered prayer rolls the god's wrath; it picks the wrath's tier | `data/prayer.toml` (`patience = 200`, `[wrath] moderate = 401, great = 601`), `world/faith/pray.rs` |
| A god's anger | a stranger's bane at some altars | one wrath table, the one source of divine punishment; its triggers asking too much, heresy, and the rite (`docs/design/defile.md`), open to later ones (§2.5) | `data/outcomes/divine_wrath.toml` (new), `world/faith/wrath.rs` (new), `Progress` (the roll count), `xtask/src/wiki/` (its table) |
| The strain's numbers | 200 the laity, 100 a priest; a point a minute | 100 for all; a point every 5 minutes | `data/prayer.toml` (`strain = 100`, `decay = "5m"`) |
| Who holds which use | the laity wounds; the priest's talents by level | everyone, by standing (§2.3) | `data/prayer.toml` (`[laity]` → one `[[favour]]` row per answered standing: `uses`, `answers`, `all`, `title`), `content/prayer.rs`, `world/faith/pray.rs` |
| The uses | seven | nine: `curse` and `identify` added, last | `data/prayer.toml` `[[use]]`, `world/faith/pray.rs`, `assets/lang/` |
| An altar of your side | home 0 %, own 50 % of strain | half price, one relation | `data/prayer.toml` `[altar]` → `[place] own = 50`; `content/altar.rs::Relation` (`Home` folds into `Own`; `Altar::home` stays for the rite and temples) |
| An altar of the other side | cold, hears, or bane, by church and by kind | heresy: −300 down to 0, 200 strain, wrath, and conversion at 0 | `world/faith/altar.rs::pray_at_altar`, `data/piety.toml` (`heresy = 300`), `data/prayer.toml` (`heresy_strain = 200`), the character's faith becomes writable in play |
| Shunned | treated as a stranger with `cold` at your own altars | silence as Unheard, no rule of its own | `world/faith/altar.rs` |
| Communion with the dark | no strain in an unholy place | half price there | `world/faith/dark_face.rs::communing_here`'s reader, `talents/communion.toml` (its words) |
| The `stranger` line of each face | said when unheard or before a bane | said when heresy converts nobody | `data/prayer.toml` `[words]`, `assets/lang/` |
| New lines | | each face's `wrath`, the wrath outcomes' messages; each faith's `taken`; Pray's words by standing, when the god is tired, and beside an altar | `data/prayer.toml` `[words]`, `data/faiths/`, `assets/lang/` |
| The priest | eight prayer talents | none of them (§2.9) | `classes/03-priest.toml`, `wiki/src/class-priest.md`, `docs/design/priest.md`'s table is history |
| Wiki | Strain, fizzle tables; piety's time and band tables; the priest's prayers | the tables of §2; the two tested examples in `wiki/src/piety.md` rewritten | `wiki/src/prayer.md`, `piety.md`, `altars-forges-springs.md`, `class-priest.md`, `xtask/src/wiki/prayer.rs`, `piety.rs`, `altars.rs` |
| Docs | | each slice edits its facts' homes | `docs/dev/prayer.md`, `faith.md`, `piety.md`, `special-rooms.md`, `spec/12-character.md` |

### 3.3 Cut

Built, and removed:

| What goes | Files and modules |
|---|---|
| The fizzle chance and its draw, the fizzle lock | `world/faith/pray.rs` (`Strain::locked`, `locked_at`, the stream `orison/fizzle/player`), `data/prayer.toml` (`fizzle_per_100`), each face's and faith's `fizzle` line |
| The hearing table (favoured 50, heard 100) | `content/prayer.rs` (`HearingRules`, `HearingRow`), `World::hearing`, `data/prayer.toml` `[hearing]` |
| The priest's eight prayer talents and the `prayer` talent effect | the eight files of §2.9, their rows in `classes/03-priest.toml`, `content/talent.rs`, `talent/faith.rs`, their lines in `assets/lang/` |
| `purify` (Daily bread's other half) | the effect, if nothing else holds it when the slice lands |
| The laity as a special case | `data/prayer.toml` `[laity]` |
| The titles Benediction and Pact | five answered standings, five names |
| Home versus own percents, and a faith's own altar percents | `content/prayer.rs::AltarStrain`, `FaithDef::altar`, `Content::altar_strain` |
| Stranger customs, per church and per kind | `content/faith.rs::Stranger`, `FaithDef::stranger`, `AltarKind::stranger`, the `stranger` field of the faith files and of `data/altars.toml`, each faith's own `stranger` line |
| The dawn's scorn | `data/piety.toml` `scorn`, `PietyRules::scorn_floor`, its branch in `piety_dawn` |
| The dawn's waning and the resting value (the owner's amendment) | `data/piety.toml` `wane`, `Wane`, `piety_dawn` (only the `dawn_sky` deed stays, `greet_dawn`), `piety_rest` (now `piety_start`) |
| Each god's own waning | `[faith.piety] wane` in the faith files, `FaithPiety::wane` |
| Piety for praying at another side's altar, and the Dark's memory of strangers | the keys `prayed_holy`, `prayed_dark`, `stranger_prayed` in `piety.toml` and `060-dark.toml`, their hook in `world/faith/altar.rs` (heresy replaces them; the alignment deed stays) |
| Wiki tables | `prayer-fizzle` (`xtask/src/wiki/prayer.rs`); `prayer-strain` is rewritten |

Designed, never built, and dropped:

| What goes | Designed in |
|---|---|
| The 1-point prayer cost that stops at the resting value | piety §4.5 |
| Favour's worth (one more answer), the strain floor of 25, a faith's own `[faith.hearing]`, a faith's own `prayer_cost` | piety §5.1, §7 |
| Pilgrimage altars | piety §4.6 |
| Offerings and the Offer ability | piety §4.7 |
| `piety_percent` on Pious and on items, `Need::Standing` | piety §4.8 |
| Anger: four tables by standing, three strike lines, a faith's own draws | piety §5.3 (§2.5's one table replaces it) |
| The shunned at shrines and at their own temple | piety §5.4 |
| The first draft's own: the −200 to 200 scale, the costs 40 and 20, the first revision's price of 10 and heresy of 100, the other side's altar answering at double, the strike on falling to Shunned, no living altar answering the Shunned, Scrift and Swīge re-pointed at piety | this document's first draft |

What a player no longer has to reason about: fizzle, lock, the laity's double strain, class
levels for prayer, standing percents, altar percents, three customs, scorn, each god's own
rates, price floors, anger by standing, offerings, pilgrimages. What is left: one hidden number shown as a word that says what prayer mends, a price, a
god whose wrath falls on those who pester or betray it, and one gamble.

## 4. Owner decisions with defaults

"Owner" marks what the owner's answers of 2026-11-29 settled; the numbers beside them are this
document's proposals within those answers. The rest are defaults to confirm.

| # | Question | Default | Whose |
|---|---|---|---|
| D1 | **The strain stays**, hidden, as the tracker of asking too much; it no longer fizzles or locks | as §2.2 | **Owner** |
| D2 | **One divine wrath table, the one source of divine punishment**: rolled when the strain makes the god upset, on each prayer at the other side's altar, and by the rite (`docs/design/defile.md`: an unspent old altar taken, the other side's altar attempted); any later design that punishes in a god's name rolls it too. It replaces the strike on falling to Shunned and any dearer price | as §2.5 | **Owner** |
| D2a | **The strain's numbers**: 100 a prayer, a point every 5 minutes, upset above 200: three in a row are fine, then about three a day. The upset prayer is still answered, at its usual price | as written | proposal |
| D2b | **The strain picks the wrath's tier** (to 400 minor, to 600 moderate, above great), and heresy adds 200 of it | as written: one tracker says how angry the god is, for both triggers, so pestering and hurried heresy both escalate, and waiting cools both. Alternative: the tier by standing, which makes a second rule | proposal |
| D2c | **The table's rows** (§2.5): seventeen outcomes, every effect one the gamble already has, great ones that can kill or cost a level or a flaw | as written, tuned in data | proposal |
| D3 | **The normal range is ±1000**; the type's ±100 000 stays, its far ends reserved for "crowning" and not designed | as §2.1 | **Owner** |
| D4 | **The price: 50 or 5 % of current piety, whichever is more**, the same for laity and priest; half (25) at an altar of your side | as §2.2. One deed per prayer was too cheap (the owner) | **Owner** |
| D5 | **The standing decides if answered**: at 0 or more, and the price may take you under | as written: the last prayer is answered, and the player learns it by the note | **Owner**; proposal (the price may take you under) |
| D6 | **Seven standings** at 650, 350, 150, 50, 0, −250, with the new names Blessed, Exalted, Chosen | as §2.1. The thresholds are a first guess at what a run earns; the slice that lands them runs the balance probe | proposal |
| D7 | **Deeds keep their worths** (1 to 10, sins to 40) | as built (the owner): a prayer is now five good deeds, and a crypt of undead about three prayers | **Owner** |
| D8 | **The dawn moves no piety**: no mend, no fade, no scorn | removed: without deeds, piety never recovers. Faiths differ in what pleases them and in their words | **Owner** (2026-11-29: "remove the entire mechanic") |
| D9 | **Starts**: 0, the priest 20, the paladin 40, as plain data; no resting value | as built, the rest removed | **Owner** (removed) |
| D10 | **Favour bands decide what prayer mends**, one table for everyone | as §2.3 | **Owner** |
| D11 | **Which band mends what** (§2.3's rows), and two answers from Exalted, all at Chosen | as written | proposal |
| D12 | **Curse lifting** is the temple's `World::decurse` exactly: worn and wielded bound things fall at your feet, still cursed; the pack is not touched. At Blessed | as written. Note the temple leaves the things cursed; so does the prayer | **Owner** (the use); proposal (the band) |
| D13 | **Identification** names everything carried, as the temple's service does. At Exalted | as written. Alternative: one item, which needs a prompt inside a prayer | **Owner** (the use); proposal (all, the band) |
| D14 | **The two new uses come last in the order**, so a prayer mends the body first | as written. A hurt character with a cursed blade below Exalted prays twice | proposal |
| D15 | **The priest loses the eight prayer talents and gets nothing in return for now** | as §2.9 | **Owner** |
| D16 | **Daily bread's `purify`** (rotten food is safe) goes with its talent | goes: the owner said the talents go. Alternative: keep it as a plain priest talent at 6 | proposal |
| D17 | **The other side's altar is heresy, by the prayer itself: no question, no dialog. Conversion is by attrition**: pray there until your piety with the old god is 0, surviving a wrath roll each time | as §2.4 | **Owner** |
| D18 | **Heresy's hit: 300 a prayer, never below 0** | as §2.4: six prayers' worth; most characters convert in one prayer, at 1000 it takes four | **Owner** |
| D18a | **At or below 0 already**: the first heretic prayer converts, with its one roll | as written: the Unheard and Shunned have nothing left to tear | proposal |
| D19 | **The convert starts at the new god's score as it stands** (0 for a stranger: Heard); the old god's score stays where it ended; deeds are judged by the new god; alignment moves only by the built deed per prayer | as written. Going back is the same road, so the wrath is the only brake on hopping; a lasting grudge of the god left behind would be one more rule, left out | proposal |
| D20 | **Heresy without conversion** (an unnamed altar, a faith your race or class cannot hold, a paladin): the hit, the strain, and the wrath, and no new god | as written: the act is the sin whether or not anyone takes you in | proposal |
| D21 | **Altars of your own side never convert**; there is no moving between churches of one side | as written. Alternative: a second act at another church's altar, which is a new command and a question, both unwanted | proposal |
| D22 | **The faithless and the Frogs' followers** are not converted by praying at an altar: refused free, as built | as built. It would be one more row (nothing to renounce) if wanted | proposal |
| D23 | **An altar of your side: half price; a home altar is one of them** | as the first draft | |
| D24 | **Shunned** has no rule of its own: the same silence as Unheard, deeper | follows from D2 (no strike outside the wrath table's triggers). Alternative: fold it into Unheard and show six words | proposal |
| D25 | **The old altar's gamble**: untouched, apart from religion | as built | **Owner** |
| D26 | **The rite** (Consecrate, Defile) | `docs/design/defile.md` (#2198) is its one home | **Owner** |
| D27 | **Scrift and Swīge** | as built, since the strain stays | |
| D28 | **Communion**: an unholy place is an altar of your side | as written | |
| D29 | **Offerings, pilgrimages, `piety_percent`, the anger tables**: dropped, not deferred | dropped. If the owner wants one kept for later it is a line on #196 | |
| D30 | **PR #2198** (the Defile draft) | #2198 stays open as the rite's design | **Owner** |
| D31 | **Every religion number is data** (`prayer.toml`, `piety.toml`, `alignment.toml`, `divine_wrath.toml`, the faith files), never a constant in code | as the rule at the top | **Owner** |

Open, not blocking: with a price of 50 and no mending by time, a character with no deeds
prays once (twice at an altar of your side) and then only after deeds, so deeds are now how
anyone prays at all (the owner's amendment). Whether Chosen at 650 is reachable in a run for the faiths with thin deed
tables (default: tune the thresholds after the probe, not the deeds); whether a dark-face prayer's `twist_passed` (+3) should stay now that it refunds part of the
prayer that earned it (default: stay, it is 3 of 50).

## 5. Migration

**From today's `main`**: prayer S1–S4 and piety P1 are merged. **PR #2194 (S5) merges as it
is**. Prayer **S6** (temples by faith) is untouched by this document and
goes ahead. Piety **P2, P3, P4** are replaced by the slices below and are
not built. The rite's slices are #2198's.

One PR each, in order, each green and playable alone, each from `main` after the one before
merges. Each translates its English into `assets/lang/fi/`, runs `cargo xtask wiki`, and edits
its facts' homes. **Every slice puts its numbers in data** (`prayer.toml`, `piety.toml`,
`alignment.toml`, `divine_wrath.toml`, the faith files), never as constants in code, and a test
loads each from its file (the owner's rule at the top).

| # | PR | Behaviour change | Touches |
|---|---|---|---|
| **T1** | **Piety re-banded**: `normal = 1000`, the seven standings; the dawn's waning, the scorn, each god's own waning, and the resting value out (the owner's amendment: the dawn moves nothing) | more words on the character screen; prayer still reads only answered or not, and is still strained as built | `content/piety.rs`, `world/faith/piety.rs`, `standing.rs`, `data/piety.toml`, the faith files' `wane`, `ui/character_screen.rs` (a text snapshot), `wiki/src/piety.md` and its two examples, `xtask/src/wiki/piety.rs`, `docs/dev/piety.md`, `spec/12-character.md` |
| **T2** | **Piety pays, the god tires**: the fizzle, the lock, and `[hearing]` out; the price; answered at 0 or more; the strain's new numbers; the wrath table and its first trigger; home folded into own at half; Communion at half | prayer is certain, costs regard, and asking too much brings wrath | `data/outcomes/divine_wrath.toml` and `world/faith/wrath.rs` (new), `xtask/src/wiki/` (the wrath table), `world/faith/pray.rs`, `standing.rs`, `altar.rs`, `dark_face.rs`, `content/prayer.rs`, `data/prayer.toml`, `talents/orison.toml` and `content/talent.rs` (the `strain` field out), the dumps (`progress`, JSON `prayer`), `wiki/src/prayer.md`, `xtask/src/wiki/prayer.rs`, `world/combat/balance_probe/tables.rs`, `docs/dev/prayer.md`, `faith.md`, `magic-items.md` |
| **T3** | **Favour mends**: §2.3's table; the uses `curse` and `identify`; Pray's name and words by standing; the eight talents, the `prayer` effect, and `[laity]` out | everyone prays alike; the priest's table is eight rows shorter | `world/faith/pray.rs`, `content/prayer.rs`, `content/talent.rs`, `talent/faith.rs`, `data/prayer.toml`, the eight talent files, `classes/03-priest.toml`, `wiki/src/prayer.md`, `class-priest.md`, `xtask/src/wiki/prayer.rs`, `docs/dev/prayer.md`, `spec/12-character.md` |
| **T4** | **Heresy**: the customs out; the other side's altar tears your god's regard, raises the strain, rolls wrath (its second trigger), and converts at 0; the piety keys for strangers' prayers out; Pray's words beside an altar | the wrong altar is a road out of your faith, paid in wrath | `world/faith/altar.rs`, `world/faith/wrath.rs`, `content/faith.rs`, `content/altar.rs`, `data/altars.toml`, the faith files (`stranger` out, `taken` in), `data/piety.toml`, `perception/truth.rs`, `wiki/src/altars-forges-springs.md`, `piety.md`, `xtask/src/wiki/altars.rs`, `docs/dev/faith.md` |

T3 and T4 each need only T2 and may land in any order.

**Saves and determinism.** T1 adds standings; T2 removes `Strain::locked` and the fizzle
stream and adds the wrath roll count to `Progress`; T4 makes the character's faith change in
play. Saves are pinned to the version, so no shim: the version bump is the integrator's. A
prayer draws nothing unless it rolls wrath: one keyed draw per roll (`wrath/weary/<n>` from
T2, `wrath/heresy/<n>` from T4), plus whatever the outcome itself draws. Replays that pray are re-created in the slice that moves them, and
said so in its PR.

**Tests.** T1: the seven bands' edges, every move stopped at ±1000 while the type still holds
more, the dawn moving no score, a faith file with `wane` refused. T2: answered at 0
and not at −1; the price at 0 and 1000 (50 both), and 25 at an altar of your side; the purse emptied by the answered prayer; no
draw before the fourth quick prayer, which is answered at its usual price and rolls wrath once;
the tier at 400, 401, 600, and 601; every wrath row loads and none touches an altar; the
strain passing at its new pace and at Swīge's; Scrift's blows; an unheard prayer adding none
and rolling nothing; the altar's and Communion's half; save and replay. T3: each standing's uses, answers, and name for both faces; a use above
the standing refused free; `curse` dropping exactly what `World::decurse` drops and leaving the
pack; `identify` naming what the temple's service names; both last in the order; a priest's
level table without the eight; a talent file with a `prayer` effect refused. T4: the 300
stopping at 0 and a score below 0 left alone; 200 strain and one wrath roll on every heretic
prayer, in the tier the strain gives; no conversion while regard is left; conversion at 0 and
from below 0 on the first prayer (the faith, the new score, the deed table that
judges the next deed, the old score kept); none for the dead; none at an unnamed altar or for
a paladin, each with the hit and the roll; no dialog and no time-free refusal anywhere on that
path; the alignment deed once per prayer; the Big Ones at plain price; no roll on a fall into
Shunned by sin. No golden: nothing new is drawn.
