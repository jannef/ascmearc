# Ascmearc — Defile: the wicked rite that gives an altar to an unhallowed faith

Design for #2197, written against `origin/main` at 54544f85a (version 0.24.0) and prayer's S5
(PR #2194, not yet merged). Nothing here is implemented.

**The owner's brief** (binding, 2026-11-29): "obviously consecrate is not the mechanic to turn
altars to evil. we need defile or something for that." Two later directions the same day, on
unspent old altars and on dedicated altars, are quoted where they are answered (§4).

**Scope.** The wicked counterpart to Consecrate: who has it, which altars it takes, what it
costs and risks, the deeds, the text, and the slices. It answers the six questions of #2197,
each with a recommended default (§9: D1–D15). **Out of scope**, and unchanged by this design:
conversion (`docs/design/prayer.md` §9), shrine stones (passive, by side: prayer §8.2), the
Sanctuary ability and its dreaded ground (`docs/dev/special-rooms.md` "Hallowed ground"),
Communion with the dark (`docs/dev/prayer.md`), the holy gifts' bands, what creatures do (no
creature works a rite), and any new unholy room.

It builds on, and does not restate: `docs/design/prayer.md` §6–§8 (altars by side, the customs
toward strangers, Consecrate re-dedicating; "prayer" below), `docs/design/piety.md` §4–§6
(deeds, each side's base table, the altar amendment; "piety" below), `docs/design/religions.md`
§4 and §8.2 ("the lore"), `docs/dev/faith.md`, and `docs/dev/special-rooms.md`.

Every number here is data and hidden in the game; the wiki states it exactly. Saves are pinned
to the version, so nothing needs a shim.

## Contents

1. What exists today
2. The design in one page
3. Who has it
4. Which altars
5. Rooms and levels
6. Cost and risk
7. Deeds
8. Text, glow, wiki, Finnish
9. Owner decisions with defaults
10. Slices
11. Tests

## 1. What exists today

- **Consecrate** (`assets/data/talents/consecrate.toml`; priest 9, paladin 12; 15 mana, one
  minute under the rest's loop; `alignment = { min = "neutral" }`, a holy gift's band): lifts an
  unholy room or level (`unholy = true`: cursed, draining, haunted) for good, a
  `Deed::Consecrated`.
- **Prayer S5** (#2194) gives it a second target: an old or a spent altar on or beside the
  player becomes a living altar named for the player's faith, of its side, glowing as that
  church. As the PR was opened it worked for a faith of either side (a Dark priestess woke a
  spent altar for the Dark), and that is what the owner's brief rejects. **This design assumes
  S5 merges with Consecrate giving altars to a goodly faith only**; if it merges otherwise,
  slice F1 narrows it (§10).
- **The deeds are ready**: `Deed::DedicatedHoly` / `Deed::DedicatedDark` (`dedicated_holy`,
  `dedicated_dark` in `assets/data/piety.toml`: +8 on the side the altar was given to, −5 on the
  other; the Mynster's own `dedicated_holy = 10`, the Weaver's and the Never-Full's
  `dedicated_holy = -10`), and alignment's `dedicated_good = 20`, `dedicated_evil = -20`.
  Nothing calls `DedicatedDark` once Consecrate is hallowed only.
- **The wicked priest has no rite.** A priest of the Dark, the Howl, the Weaver, the
  Never-Full, the Reckoner, or the Old Scales holds Consecrate (which displeases their god when
  it lifts a room: the wicked base's `consecrate = -5`, the Dark's −15) and **Communion with the
  dark** (a passive, read by face: prayers cost nothing in an unholy place). At 50, Sanctuary
  lays dreaded ground for a dark face. None of these gives an altar to a wicked god.
- **The lore already has the act**: Brother Osrick's chapel holds "an altar he defiled"
  (`vaults/unhallowed_chapel.toml`, placed `faith = "dark"`), and the lore's inventory row 12
  said "Consecrate makes it the Mynster's". Prayer D7 left a living altar of another faith
  untouchable in step 2: "that is holy war, which conversion and piety should price". Piety now
  exists to price it.
- **The altar that strikes back is built**: prayer S4's `bane` custom (`altar_bane`: one draw
  among the old altar's bane outcomes, never the great tier, never one that bursts or changes
  the altar).

## 2. The design in one page

- **Defile** is a second rite beside Consecrate: a granted class ability of the **priest** at
  level 9, in the abilities menu's Faith group. It works only for a priest whose faith is of the
  **wicked** side, and is listed only for one (§3).
- **Each rite gives an altar to the priest's own faith**: Consecrate to a goodly faith
  (hallowed), Defile to a wicked one (unhallowed). Same mana, same minute, same interruption
  (§6.1).
- **Which altar decides what the rite is** (§4), one ladder for both rites:
  - a **spent** altar is woken, free: whatever listened has stopped;
  - a living altar **of the priest's own side** (another church's, or nobody's) flips to their
    faith, free: no roll, no risk;
  - an **old altar that still answers** is wrested from the old powers, and **they answer**
    (§6.3): the rite succeeds, something befalls the priest, and a grudge follows them to the
    next old altar. Taken alive, the altar is a better one than a cold one woken;
  - a living altar **of the other side** is an **attempt** (§6.4): it can fail, and the altar's
    god answers either way.
- Two kinds of altar are never taken: a church's **home** altar and an altar with a
  **pilgrimage** (§4.3).
- **Altars only.** Defile makes no room or level unholy (§5).
- **One deed**, the one that exists: `dedicated_dark`. A church whose living altar is turned by
  the other side writes it into its book on the player (§7).
- Consecrate keeps everything else it does: unholy rooms and levels, its band, its deed.

So the two rites, side by side:

| | Consecrate | Defile |
|---|---|---|
| Who | priest 9, paladin 12 | priest 9 |
| Works for | Neutral or better (a holy gift's band) | a wicked faith (the faith's side; no band) |
| Rooms and levels | lifts cursed, draining, haunted | nothing |
| Spent altar | woken hallowed, free | woken unhallowed, free |
| Living altar of its own side | a hallowed one flips, free | an unhallowed one flips, free |
| Old altar that still answers | wrested; the old powers answer | wrested; the old powers answer |
| Living altar of the other side | an attempt on an unhallowed one | an attempt on a hallowed one |
| Deed | `consecrate` (room, level); `dedicated_holy` (altar) | `dedicated_dark` |

## 3. Who has it

**The priest, at level 9**, with Consecrate and Communion: a third line there in
`assets/data/classes/03-priest.toml`, a talent `defile` (`tree = "class"`, `granted = true`,
`systems = ["mana"]`), one file `assets/data/talents/defile.toml`. Every priest holds it, as
every priest holds Communion; like Communion **it acts only for a wicked faith**, asked where it
acts: the player's faith's **side** is evil (`Content::faith(..).side`, the rule altars already
use; a faith file's own `side` is honoured).

- **No band.** `docs/dev/alignment.md` allows a band only on a holy gift or a band-gated
  passive, and prayer §8.1 already moved Communion from its band (`max = "callous"`) to the
  face. A wicked rite read by the god it is worked for is the same rule. A Kind priestess of the
  Dark may defile; it costs her alignment (§7), which is alignment's own consequence.
- **The standing gates nothing.** Consecrate asks no standing either (piety §5.5). A shunned
  priest of the Howl can still give the Howl a spent, an old, or another wicked god's altar, and
  the deed is a way back. Only the attempt on the other side's altar reads the standing, as its
  odds (§6.4).
- **Listed only for a wicked faith**, in the Faith group after Consecrate. A Mynster sister's
  menu never shows it (prayer D12's rule: nothing in the menu that does nothing). `use:defile`
  from the command line without a wicked faith is refused free.
- **Not the paladin** (a holy faith only, by `faith = "holy"`), **not the laity**, and **no
  faith-granted ability**: no faith grants an ability today, the goodly laity has no Consecrate
  either, and the necromancer and the cultist are creatures, not classes. A later wicked class
  takes the talent with one line in its file.

## 4. Which altars

**The owner's directions** (binding, 2026-11-29), which this section and §6 answer:

- "let's allow consecrate and defile to also convert unspent old altar, but that should have a
  hook. there should be some consequence in doing so."
- "allow consecrate and defile attempts on dedicated altars. defile autoflips a wicked altar,
  consecrate autoflips a hallowed altar. doing it evil->good and good->evil should be risky."

Read here as: both rites may target any altar with a record, and the altar's state decides what
the rite is. **One ladder, for both rites**:

| The altar | The rite | Roll | What it costs beyond mana and a minute |
|---|---|---|---|
| **spent** (any `spent_altar`) | wakes it | none | nothing |
| **living, of the priest's side**: another church's, or unnamed | flips it | none | nothing |
| **old and unspent** (side unaligned, still answering) | wrests it | none | the old powers answer, and bear a grudge (§6.3) |
| **living, of the other side** | an attempt | yes (§6.4) | the altar's god answers, win or lose |
| the priest's **own faith's** | refused free | | |
| a **home** altar, an altar with a **pilgrimage** | refused free (§4.3) | | |

Done, on every rung, the record is `Altar { side: the priest's, faith: Some(the priest's), home:
false }`, the cell the living `altar`, its light the faith's `glow`. From then on it is an altar
of that faith like any other: every faith of its side prays there at half strain, and toward
strangers it has the custom of the faith it is named for (the Dark's hears anyone; the deep
powers' and the Old Scales' strike: prayer §7.2). Items lying on it stay where they are.

The search is Consecrate's (the cell the priest stands on, then `Dir::ALL`; the first *eligible*
altar). **Precedence** stays S5's: Consecrate lifts an unholy room first, then a level-wide
effect, then takes an altar on the next use.

### 4.1 Spent altars: free

Any `spent_altar`, whatever it was (the ruined chapel's, named the Mynster's; the dark chapel's;
a spent old one). Nothing listens there, so nothing objects: no roll, no answer, no dialog. This
is S5's rule and it stands.

### 4.2 Living altars of the priest's own side: a free flip

**Defile on an unhallowed altar, Consecrate on a hallowed one**: the altar becomes the priest's
faith's at the end of the minute. No roll, no strike, no dialog. That covers an unnamed altar of
the side (it gains the name) and one named for another church of the side (a priest of the Dark
takes the Weaver's; a Glimmering sister takes a Mynster chapel's).

- **It is still the deed** (§7): `dedicated_dark` or `dedicated_holy`, once per altar.
- **The church that lost it does not write it down.** The gods of one side already share their
  altars (any faith of the side prays at any of them at half strain), so little is taken; and
  the only deed there is to credit, `dedicated_holy` read by a goodly church's own table, would
  *please* the church that lost the altar. So by default nothing is written. A church that
  should mind (the deep powers are jealous) can price it later with one key of its own in its
  faith file; that is noted as open in §9, not proposed.
- **What changes is real**: the altar's custom toward strangers becomes the new faith's (a
  Weaver's altar that struck strangers, taken for the Dark, hears anyone), and its name and
  light.

### 4.3 The two that stand fast

Kept, for every rung, refused free with a line (§8.1):

| Never taken | Which | Why it is still needed |
|---|---|---|
| a **home** altar (`Altar::home`) | the Mynster of Cēaptūn, the Glimmering of Gimmwīc | the record's `home` is what the temple around it reads: its services are sold from beside it and its own faithful pray there at no strain. Taken, the temple would stand around another god's altar, and the free flip would let a Glimmering sister do that to the Mynster in a minute. |
| an altar with a **pilgrimage** (piety §4.6) | Cynebald's altar (Līctūn crypt 10), the sunken high altar (Fennmynster 8) | a pilgrimage is kept *at that altar for that faith*; turning it would end the pilgrimage for the run. And the lore: the high altar is "the one altar the cult could not turn". |

Both are a handful of placed altars. Everything else is open: generated altars of every side,
the vault chapels (Shrine, the Reliquary, the Conventicle), Līctūn's chapel and the priests'
chamber, Fennmynster's generated altars, and **Osrick's**: a Mynster priest who kills him may
try to consecrate the altar he defiled, as the lore's row 12 always said; a priest of the Dark
finds it already theirs.

**No softlock.** Nothing the victory needs reads an altar's side or whether it stands. A quest
item on an altar is taken as before whatever the altar becomes; the reliquary's altar is exempt
anyway. An old altar that breaks under the rite (§6.3) is one the gamble could already break.

## 5. Rooms and levels

**Defile makes nothing unholy.** No room, no level, no new room effect.

- The inverse of Consecrate's lifting would hand a wicked priest **Communion's ground wherever
  they stand**: Communion makes prayers cost nothing in a cursed, draining, or haunted place, so
  a rite that makes such a place is free prayer on demand.
- The dark already has ground of its own making: Sanctuary under a dark face lays dreaded
  ground (level 50), bounded in size and time.
- The owner asked for the rite that turns altars. Nothing in that needs a room.

If the owner wants it anyway, the smallest honest version is noted here and **not** proposed:
taking a *living hallowed* altar also makes the altar's room `cursed` (the dead rise there),
only where the altar stands in a room of its own. It would need the room's effect to be saved as
a change, and Communion's free prayer weighed again.

## 6. Cost and risk

### 6.1 Cost

As Consecrate, in the talent's own data (`effects = [{ kind = "defile", mana = 15, time = "1m"
}]`): the mana is spent when the rite begins, the minute runs under the rest's loop
(`World::keep_at`), and anything that would stop a rest stops it. Interrupted, nothing is taken,
nothing answers, and the mana and the time are gone. The abilities menu greys it without its
mana, as it greys Consecrate.

### 6.2 Risk: the ladder

| Rung | Does the rite succeed? | What answers |
|---|---|---|
| spent altar | always | nothing |
| living altar of the priest's side | always | nothing |
| old altar, unspent | always, unless the altar breaks under a deep grudge | the old powers: one bane, by the grudge; then the grudge deepens (§6.3) |
| living altar of the other side | by a roll the priest's standing weights | the altar's god: a parting blow on success, a harder one on failure (§6.4) |

Every strike on this ladder is **one draw among the old altar's bane outcomes**, through prayer
S4's `altar_bane` given the tiers it may draw, **never the great tier**: nothing here lessens a
character for ever. No number is shown; the two risky rungs are told beforehand (§6.5).

### 6.3 An old altar that still answers: the old powers answer

A spent altar is a stone. An unspent old altar is not: something still listens there, and
anyone may kneel and take its gamble. A priest who works their rite on one is not waking a cold
altar, they are **taking it from whoever holds it**, and the holder is still there for the whole
minute. This is the rule the owner asked for: taking it has a consequence. It is built as a
moment, not a fee: the priest is warned in words, chooses, and something happens that they will
remember at the next old altar.

**Recommended: the answer and the grudge.**

1. **The tell.** Before the rite begins the one dialog asks (§6.5): something old still listens
   here, and will not give the altar up quietly. Leaving costs nothing. If the priest already
   bears the grudge, the dialog says so in its words: it knows them.
2. **The rite succeeds.** At the end of the minute the altar is the priest's faith's. There is no
   roll for *whether*: the stakes are in what the old powers do about it.
3. **They answer, once**: one bane from the gamble's own table (`dead_altar.toml`), from a keyed
   stream of its own (`rite/answer/<x>,<y>`), told by a line before it. **How hard depends on
   the grudge the priest already bears**:

   | Grudge borne | The answer is drawn among | In play |
   |---|---|---|
   | none | the minor banes | a scorch, a hex, a lighter purse, something stirring |
   | one degree | the minor and the moderate banes, none that bursts (S4's pool as it is) | may be a sickness, a withering, fire from above |
   | two or three | the moderate banes, **`burst` among them** (5 of their 34) | about one time in seven the old powers break the altar rather than give it: fire, rubble, no altar, no deed |

4. **The grudge.** After the answer the priest gains one degree of a new status, **Begrudged**
   (`begrudged`: `max = 3`, `stacking = "add"`, `eases = 86400`, a day a degree; nothing cures
   it but time). It is in the status list like any other, so the risk of the next theft is
   something the player reads off their own character. It does two things and nothing else:
   - it sets the tier of the next answer (the table above);
   - **the gamble turns against its bearer**: at any old altar, each degree moves 10 from
     the boon's weight to the bane's (35/30/35 becomes 25/30/45, 15/30/55, 5/30/65; one key,
     `grudge = 10`, in `dead_altar.toml`). The old powers know who robbed them.
5. **What the priest gains: a wrested altar.** The power was still in the stone when it was
   taken. The record carries `wrested: true`, and the priest's side prays there at a quarter
   strain where a woken altar gives half (`prayer.toml` `[altar]`: `wrested = 25` beside `home =
   0`, `own = 50`). Look mode says the old carvings still show under the new name.

**Why this is a choice and not a tax.** The same altar offers three plays, and each is sound for
some character:

- **Gamble at it** as anyone may, for the boons, until it goes cold or bursts.
- **Spend it, then wake it**: the gamble's banes and its small chance of a burst are the price,
  the rite is then free, and the altar is an ordinary one (half strain).
- **Wrest it alive**: no gamble's boons, one certain answer whose weight the priest can read
  beforehand, a grudge that makes every other old altar worse to gamble at for a day or more,
  and the better altar.

The grudge is also pacing the player controls: one theft and a day's patience keeps every answer
minor; three old altars taken in an afternoon may end with one of them in rubble.

**Alternatives** (each replaces steps 3–5; the tell stays):

- **A. The last gamble, against you.** The rite's end rolls the whole gamble once more as a
  prayer would, with the kinds turned (`boon 15 / nothing 20 / bane 65`), great tier and `burst`
  included. No status, no flag on the altar. The cheapest to build and the swingiest: one roll
  that is usually bad, now and then a parting gift, rarely a character lessened for ever by
  their own class's rite. Nothing follows the priest afterwards, so the second theft is the
  same as the first.
- **B. A warden answers.** No bane: something comes for the thief. Always the gamble's
  `answered` effect (`summon = { near = "feature", danger = 4 }`), `damned`'s pack under a
  grudge. The consequence is a fight at the altar and the gain is whatever it drops. A clear
  beat, but it reads the same every time, and a strong character takes it as free experience.

Rejected: one flat bane with nothing after it (that *is* the tax), and a chance to fail (the
risk of failing belongs to the other side's altars, §6.4; two rungs with the same risk would
read as one).

### 6.4 A living altar of the other side: an attempt

Defile on a hallowed altar, Consecrate on an unhallowed one. A god holds it, and a god holds the
priest: **the rite is their god's strength against the other's, and it can fail**.

1. **The tell.** The one dialog asks first (§6.5), and says in words how the priest stands with
   their own god, which is what the roll reads.
2. **The roll**, at the end of the minute, from a keyed stream (`rite/turn/<x>,<y>`): the chance
   is the priest's **standing with their own god** (piety's four bands, which the player already
   reads in words on Pray), less a step when the altar is **named for a church** (a tended altar
   is harder than one nobody claims). Data, in `prayer.toml` `[rite]`:

   | Standing | Unnamed altar | Named for a church |
   |---|---:|---:|
   | favoured | 85 | 70 |
   | heard | 65 | 50 |
   | unheard | 35 | 20 |
   | shunned | 15 | 0 |

   (`turn = { favoured = 85, heard = 65, unheard = 35, shunned = 15 }`, `named = -15`.) A
   shunned priest cannot turn a church's altar: their god is not behind them. This is the one
   place the rites ask the standing (§3); the free rungs never do.
3. **Success**: the altar turns, the deed is done (§7), and the god that held it **strikes once
   as it goes**: one **minor** bane (`rite/strike/<x>,<y>`), told by a line. Winning is not
   free, but it is never worse than a scorch or a hex.
4. **Failure**: the altar stands as it was. The mana and the minute are gone, no deed is done,
   and the altar's god answers: one bane, **minor or moderate** (S4's pool exactly: what a deep
   power's altar already does to a stranger who prays there). The priest may try again; each
   try is the whole price again.
5. **The church remembers the attempt**, won or lost, when the altar is named for one (§7).

No piety strike is added on either outcome: piety's strikes are the priest's own god's (piety
§5.3), and the altar's god is not theirs. No creature is roused, no faction turns: who sees an
altar turned and what they do about it is not in this design (§9, open).

### 6.5 The tell: one dialog, two rungs

The free rungs begin at once. The two risky rungs ask first, with the one parameterized dialog,
opened by `input` before the action as a step's dialogs are (`ui/step_dialogs.rs`; the action
itself is unchanged, so `use:defile` in action text acts without asking). Two options, **Go on**
and **Leave it**; leaving spends nothing. The text is words only, chosen from what the player's
own character shows:

| Rung | Read from | Says |
|---|---|---|
| old altar, no grudge | the status | something old still listens here; it will not give the altar up quietly |
| old altar, begrudged | the status' degrees | it knows you (one degree); it has not forgiven you, and would sooner break the stone (two or three) |
| other side's altar | the standing's band, the altar's name | whose altar it is, and where your god stands: close behind you, with you, far from you, turned from you |

Look mode needs nothing new for the first tell: an unspent old altar already looks alive and a
spent one cold.

## 7. Deeds

**One deed, the existing one.** Every altar Defile gives its god, on any rung, is
`Deed::DedicatedDark` through `World::player_did`: alignment's `dedicated_evil` (−20) and the
priest's own god's `dedicated_dark` (the wicked base's +8). Consecrate's altar stays
`Deed::DedicatedHoly`. No table gains a key, no faith file changes. The deed is done when the
altar turns: a failed attempt (§6.4) and an old altar that breaks (§6.3) are no deed. Each altar
can be taken once by one priest (afterwards it is their own faith's), so the deed is bounded by
the altars found.

**The church remembers, across the sides.** When the altar was **living, of the other side, and
named for a church**, every attempt, won or lost, is credited to that church's entry on the
player by that church's own table (`World::please_faith(the altar's faith, deed)`, the hook
`stranger_prayed` uses): the Mynster's book reads `dedicated_dark` at the goodly base's −5, the
Dark's reads `dedicated_holy` at the wicked base's −5. Nothing reads another god's entry until
conversion (piety §7.5), and it wanes like any entry. A faith file may deepen it with its own
key. **Within a side nothing is written** (§4.2).

| The act | Alignment | The priest's own god | The altar's named church |
|---|---:|---:|---:|
| Defile a spent altar (a priest of the Dark) | −20 | +8 | none |
| Wrest an old altar for the Dark | −20 | +8 | none (and the grudge) |
| Defile the Weaver's altar for the Dark (a flip) | −20 | +8 | none (same side) |
| Defile a living altar of the Mynster, and win | −20 | +8 | the Mynster −5 |
| The same, and fail | 0 | 0 | the Mynster −5 |
| Defile a living unnamed hallowed altar, and win | −20 | +8 | none (no name) |
| Consecrate Osrick's altar (a Mynster priest), and win | +20 | +10 | the Dark −5 |

## 8. Text, glow, wiki, Finnish

### 8.1 Text

All in `assets/lang/en/messages/classes.toml` beside Consecrate's, each translated into
`assets/lang/fi/` in the same PR. No line says a number.

| Key | English | When |
|---|---|---|
| talent `defile` name | Defile | the menu |
| talent description | "Work a dark rite for a minute at an altar (an ability, paid in mana): it becomes your god's, an unhallowed altar. A cold altar or another dark god's goes quietly. An old one that still answers, or a hallowed one, does not. Only a wicked god answers." | the menu, the talent list |
| `begin_to_defile` | "You lay your hands on the altar and begin the rite." | the rite begun |
| `altar_defiled` (role `faith`) | "The altar is the Dark's now." | done; Consecrate's `altar_consecrated` pattern |
| `altar_resists` | "The altar's light gutters, and something in it turns on you as it goes." | a won attempt, before the strike (§6.4), either rite |
| `altar_holds` | "The altar's light flares, and holds. Its god has noticed you." | a failed attempt, before the bane (§6.4), either rite |
| `old_powers_answer` | "The old carvings crack, and something in the stone answers you." | an old altar wrested, before the answer (§6.3), either rite |
| a wrested altar's look line | "The old carvings still show under the new." | look mode |
| status `begrudged` | name "Begrudged"; start "Something old has marked you."; end "The old powers have forgotten you." | the status (§6.3) |
| the rite's dialogs | §6.5's lines, in `assets/lang/en/ui/step_dialogs.toml`; options "Go on" / "Leave it" | before the two risky rungs |
| `nothing_to_defile` | "There is no altar here to defile." | refused free |
| `altar_stands_fast` | "This altar will not be turned." | a home or pilgrimage altar, either rite, refused free |
| `stop_the_rite`, `stop_rite_came` | "You break off the rite." / as Consecrate's with who came | interrupted |

Consecrate's own description gains the same rungs as its slices land (§10). The Finnish name
proposed: **Häpäise** (the talent), "Alttari on nyt Pimeän." (the Dark's `altar_defiled`); the
slice's PR reviews the rest (`cargo xtask lang --check --strict fi`).

### 8.2 Glow and look

Nothing new is drawn. The altar's light becomes the priest's faith's `glow` (`altar_dark`,
`altar_weaver`, `altar_never_full`, `altar_reckoner`, `altar_old_scales`; the Howl's is the
unhallowed red, `altar_evil`), all in `lights.toml` since S3. Look mode names it "unhallowed
altar" with the faith's `altar_description`. Captures before and after on the PR for the owner's
visual review; no golden (a text snapshot and a dump see everything else).

### 8.3 Wiki and docs (each slice edits the homes of the facts it changes)

- Wiki: `altars-forges-springs.md` "Giving an altar to your faith" (both rites, the ladder,
  the two that stand fast, the old powers' answer and the grudge, the attempt's odds), the
  generated status table (Begrudged) and the old altar's table (the grudge's shift), `class-priest.md` (the ability), `alignment.md` and the
  generated piety and alignment tables (no new rows: the keys exist), `dungeon-guide.md`
  (Osrick's altar can be taken back), `wiki/TERMS.md` (Defile). Written for players, exact
  numbers, each term linked once per section.
- `docs/dev/faith.md` ("Consecrate and shrines" becomes the two rites), `docs/dev/special-rooms.md`
  (Consecrate's paragraph), `docs/dev/piety.md` (the hook row), `spec/07-generation.md` where S5
  put Consecrate's altar, `talents/README.toml` (the `defile` effect), `docs/dev/cli.md` if
  `use:defile` needs a line. `docs/design/prayer.md` D7 and §8.1 get an "amended" note pointing
  here.

## 9. Owner decisions with defaults

| # | Question | Default |
|---|---|---|
| D1 | **The name** | Defile (`defile`); Finnish Häpäise |
| D2 | **Who gets it** | the priest at level 9, beside Consecrate and Communion; not the paladin, not the laity, no faith-granted ability |
| D3 | **What gates it**: a band (a `max`, mirroring Consecrate's `min`), or the faith? | the faith's side: it works for a wicked faith whatever the band, as Communion reads the face; the standing gates nothing (it weights D6's roll only) |
| D4 | **In the menu for a goodly priest?** | no: listed only for a wicked faith |
| D5 | **Spent altars** | yes, free, for both rites: no roll, nothing answers |
| D6 | **A living altar of the other side** (owner: "should be risky") | an attempt, for both rites: a roll weighted by the priest's standing with their own god (85 / 65 / 35 / 15), 15 less at an altar named for a church; failure leaves the altar standing and may be tried again |
| D7 | **The exceptions** | a home altar and an altar with a pilgrimage are never taken, on any rung, by either rite (§4.3 says why both are still needed) |
| D8 | **Rooms and levels**: does Defile make a place unholy? | no: altars only (§5 names the smallest version if wanted) |
| D9 | **Cost** | Consecrate's: 15 mana, one minute, interruptible, on every rung |
| D10 | **Backlash**: the ladder | spent: none. Own side: none. Unspent old: D14. Other side: the altar's god strikes, one minor bane on success, one minor or moderate bane on failure. Never the great tier anywhere |
| D11 | **A god's anger across the sides** | those strikes, and the named church's book on every attempt, won or lost (−5 by the existing key); no piety strike, nobody roused |
| D12 | **Deeds** | `Deed::DedicatedDark` for every altar Defile turns, `DedicatedHoly` for Consecrate's: alignment ∓20, the side's base +8; none for a failed attempt; no new deed, no new key |
| D13 | **Text and glow** | §8.1's lines; the faith's existing altar light; nothing new drawn |
| D14 | **An unspent old altar** (owner: "that should have a hook") | **the answer and the grudge** (§6.3): a dialog warns; the rite succeeds; the old powers answer with one bane whose tier rises with the grudge already borne (minor; minor or moderate; moderate, where the altar may burst instead of being given); the priest becomes Begrudged a degree (a day each, to three), which also turns the gamble at every old altar against them; the altar taken alive is a **wrested** one, a quarter strain where a woken one gives half. Alternatives: **A** the whole gamble rolled once against the priest (15/20/65, great tier in, nothing lasting); **B** a warden is summoned to fight for it |
| D15 | **A living altar of the priest's own side** (owner: "autoflips") | flips free for both rites: no roll, no strike, no dialog; it is still the deed; the church that lost it writes nothing |

Open, not blocking: whether people who see an altar turned should react (default: no, until
conversion's design prices apostasy and holy war together); whether the Dark should prize the
rite as the Mynster prizes its own (`dedicated_dark = 10` in `060-dark.toml`; default: the base
+8 stands); whether a jealous church should mind losing an altar within its side (default: no;
one key in its faith file when wanted); whether D14's wrested altar is wanted at all (without
it the hook still stands, and the choice leans toward spending the altar first).

## 10. Slices

One PR each; each green and playable alone. F1 starts from `main` after #2194 merges; F2, F3,
and F4 each need only F1 and may land in any order.

| # | PR | Behaviour change | Touches |
|---|---|---|---|
| **F1** | **Defile, spent and old altars** (D1–D5, D9, D12, D13): the talent and its effect, `ClassActive::Defile`, the rite under `keep_at`, the side gate and the menu listing, `DedicatedDark`; Consecrate's altar narrowed to a goodly faith if S5 did not; text, Finnish, wiki, docs. An unspent old altar is taken as S5 takes it, free, until F3 | a wicked priest gives spent and old altars to their god | `assets/data/talents/defile.toml` (new), `classes/03-priest.toml`, `world/classes/defile.rs` (new; the altar search shared with `consecrate.rs` in a small `world/classes/rite.rs`), one line each in `class_ability.rs` and `ability.rs`, `messages/classes.toml` |
| **F2** | **The free flip and the two that stand fast** (D15, D7): a living altar of the priest's side as a target for both rites; home and pilgrimage altars refused with their line | a priest takes another church's altar within their side | `rite.rs`, the wiki's and `docs/dev/faith.md`'s rows |
| **F3** | **The old powers answer** (D14): the rung's dialog, the answer by the grudge, `begrudged` and the gamble's `grudge`, `Altar::wrested` and `[altar] wrested`, its look line; both rites | taking an unspent old altar has its hook | `rite.rs`, `assets/data/status/<n>-begrudged.toml` (new), `outcomes/dead_altar.toml` (one key), `prayer.toml`, `content/altar.rs`, `world/faith/altar.rs` (`altar_bane` takes its tiers; the gamble reads the grudge), `ui/step_dialogs.rs`, `ui/step_dialogs.toml`, the status' wiki row |
| **F4** | **The other side's altars** (D6, D10, D11): the attempt and its roll (`prayer.toml` `[rite]`), the strike on success and on failure, the named church's book, the rung's dialog; Consecrate's description | Defile may turn hallowed altars and Consecrate unhallowed ones; Osrick's altar can be taken back | `rite.rs`, `prayer.toml`, `world/faith/altar.rs`, `ui/step_dialogs.rs`, the wiki's and `docs/dev/faith.md`'s rows |

F3 and F4 share two small pieces (`altar_bane` taking the tiers it may draw, and the rite's
dialog): whichever lands second reuses the first's. F2's pilgrimage exception needs piety P2
(the pilgrimage on the altar record); if F2 comes first it exempts home altars only and P2 adds
the pilgrimage's line.

Saves and determinism: a new talent effect and `Spent` variant, a status, and one field on the
altar record, all pinned to the version. The draws are keyed and few: F3's answer
(`rite/answer/<x>,<y>`), F4's roll and strikes (`rite/turn/…`, `rite/strike/…`). No golden
changes (nothing new is drawn; the implementer greps the manifest for the shrine scene as S5
did).

## 11. Tests

- **F1** (`world/classes/defile_tests.rs`): a spent Mynster altar woken for the Weaver (record,
  side, terrain, glow, `dedicated_dark`, alignment falling, then own and nothing more to
  defile); an old altar given to the Dark; a Mynster priest refused free and not offered the
  ability; a living altar refused in F1; interruption takes nothing; a Kind priestess of the
  Dark succeeds; a Dark priest's Consecrate finds no altar; saving mid-rite. A menu case in
  `ui/screen_snapshots.rs` (a Dark priest's Faith group). A replay with `use:defile`, created
  and verified, and a dump of the `rooms` layer showing `altar at (x, y): evil, dark`.
- **F2**: a Weaver's altar flipped for the Dark with no draw made and no book written, its
  custom toward strangers now the Dark's; an unnamed hallowed altar named by Consecrate; the
  priest's own faith's altar refused free; a home altar and a pilgrimage altar refused free for
  both rites.
- **F3**: an unspent old altar wrested with no grudge (a minor bane only, over many keys; the
  record `wrested`; one degree of `begrudged`); with one degree (never `burst`); with two (only
  moderate banes; a key that draws `burst` leaves rubble, no record, no deed, and the grudge
  still deepens); never the great tier; the grudge easing a degree a day; the gamble's kinds
  under each degree; a wrested altar's strain against a woken one's; a spent altar draws
  nothing and lays no grudge; interruption draws nothing. A `ui/screen_snapshots.rs` case for
  the dialog with and without the grudge.
- **F4**: the roll's chance at each standing, named and unnamed (a shunned priest never turns a
  church's altar); success (the altar turned, the deed, one minor bane); failure (the altar as
  it was, no deed, a minor or moderate bane, never one that changes the altar, and a second try
  allowed); the Mynster's entry written on a won and on a lost attempt, none at an unnamed
  altar; a Mynster priest consecrates an altar placed `faith = "dark"`; the room lifted before
  the altar still holds. A snapshot case for the dialog at two standings. A replay with a failed
  and a won attempt, created and verified.
