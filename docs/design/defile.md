# Ascmearc — Defile: the wicked rite that gives an altar to an unhallowed faith

Design for #2197, written against `origin/main` at 54544f85a (version 0.24.0) and prayer's S5
(PR #2194, not yet merged). Nothing here is implemented.

**The owner's brief** (binding, 2026-11-29): "obviously consecrate is not the mechanic to turn
altars to evil. we need defile or something for that."

**Scope.** The wicked counterpart to Consecrate: who has it, which altars it takes, what it
costs and risks, the deeds, the text, and the slices. It answers the six questions of #2197,
each with a recommended default (§9: D1–D13). **Out of scope**, and unchanged by this design:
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
- **It does to an altar what Consecrate does, for the other side**: an old or a spent altar on
  or beside the priest becomes a living **unhallowed altar** named for their faith, glowing as
  that faith (§4.1). Same mana, same minute, same interruption, no chance of failure (§6).
- **It also takes a living hallowed altar**, which is what the lore's word means. Consecrate,
  symmetrically, takes a living unhallowed one. Two kinds of altar are never taken: a church's
  **home** altar and an altar with a **pilgrimage** (§4.2). A living altar **strikes once as it
  goes** (§6.2); an old or spent one does nothing.
- **Altars only.** Defile makes no room or level unholy (§5).
- **One deed**, the one that exists: `dedicated_dark`. A living altar named for a church is
  also written into that church's book on the player (§7).
- Consecrate keeps everything else it does: unholy rooms and levels, its band, its deed.

So the two rites, side by side:

| | Consecrate | Defile |
|---|---|---|
| Who | priest 9, paladin 12 | priest 9 |
| Works for | Neutral or better (a holy gift's band) | a wicked faith (the faith's side; no band) |
| Rooms and levels | lifts cursed, draining, haunted | nothing |
| Old or spent altar | a goodly faith's, hallowed | a wicked faith's, unhallowed |
| Living altar of the other side | takes an unhallowed one (§4.2) | takes a hallowed one (§4.2) |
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
- **The standing is not asked.** Consecrate asks no standing either (piety §5.5). A shunned
  priest of the Howl can still give the Howl an altar, and the deed is a way back.
- **Listed only for a wicked faith**, in the Faith group after Consecrate. A Mynster sister's
  menu never shows it (prayer D12's rule: nothing in the menu that does nothing). `use:defile`
  from the command line without a wicked faith is refused free.
- **Not the paladin** (a holy faith only, by `faith = "holy"`), **not the laity**, and **no
  faith-granted ability**: no faith grants an ability today, the goodly laity has no Consecrate
  either, and the necromancer and the cultist are creatures, not classes. A later wicked class
  takes the talent with one line in its file.

## 4. Which altars

### 4.1 Old and spent altars

Exactly Consecrate's second target, by the same search (the cell the priest stands on, then
`Dir::ALL`; the first *eligible* altar, so a living one beside it does not block):

- an **old altar** (a record of side unaligned on the `altar` terrain), and
- any **`spent_altar`**, whatever it was (the ruined chapel's, named the Mynster's; the dark
  chapel's; a spent old one).

Done, the record is `Altar { side: evil, faith: Some(the priest's), home: false }`, the cell the
living `altar`, its light the faith's `glow`. The gamble is gone there for good. From then on it
is an unhallowed altar like any other: every wicked faith's own at half strain, and toward
strangers it has the custom of the faith it is named for (the Dark's hears anyone; the deep
powers' and the Old Scales' strike: prayer §7.2). Items lying on it stay where they are.

### 4.2 Living altars: both rites take the other side's

**Defile takes a living hallowed altar; Consecrate takes a living unhallowed one.** This
replaces prayer D7's "never" for these two rites and nothing else. The result is the same record
as §4.1, on the taker's side and named for their faith. An altar already of the priest's own
side is never a target (refused free, as today): no rite renames an altar within a side.

**Two kinds are never taken**, by either rite, refused free with a line (§8.1):

| Never taken | Which | Why |
|---|---|---|
| a **home** altar (`Altar::home`) | the Mynster of Cēaptūn, the Glimmering of Gimmwīc | a church's own house: its temple stands around it and serves from beside it |
| an altar with a **pilgrimage** (piety §4.6) | Cynebald's altar (Līctūn crypt 10), the sunken high altar (Fennmynster 8) | the lore: the high altar is "the one altar the cult could not turn" |

Everything else living is open: generated hallowed and unhallowed altars, the vault chapels
(Shrine, the Reliquary, the Conventicle), Līctūn's chapel and the priests' chamber, Fennmynster's
generated altars above and below, and **Osrick's**: a Mynster priest who kills him can
consecrate the altar he defiled, as the lore's row 12 always said; a priest of the Dark finds it
already theirs.

**Precedence** stays S5's: Consecrate lifts an unholy room first, then a level-wide effect, then
takes an altar on the next use. Among altars each rite takes the first eligible in search order,
old, spent, or living alike.

**No softlock.** Nothing the victory needs reads an altar's side. A quest item on an altar is
taken as before whatever the altar becomes; the reliquary's altar is exempt anyway. A goodly
character whose nearest hallowed altar was defiled by nobody but themselves does not exist: one
run has one priest of one faith.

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
(`World::keep_at`), and anything that would stop a rest stops it. Interrupted, nothing is taken
and the mana and the time are gone. **There is no roll**: a rite that runs its minute succeeds.
The abilities menu greys it without its mana, as it greys Consecrate.

### 6.2 Risk: a living altar strikes once as it goes

An old or a spent altar has nobody left to object. **A living one does**: as the rite ends and
the altar turns, the god that held it strikes the priest once: **one draw among the bane
outcomes prayer S4's `bane` custom already uses** (`altar_bane`: the old altar's banes, never
the great tier, never one that bursts or changes the altar), from a keyed stream of its own
(`defile/bane/<x>,<y>`), told by a line before it (§8.1). The same holds for Consecrate taking
an unhallowed altar. It is bounded exactly as a stranger's prayer at a deep power's altar is:
nothing for ever, no level lost.

**The hallowed god's anger is that strike and the book (§7), and nothing more.** No piety
strike is added: piety's strikes are your own god's (piety §5.3), and a hallowed god is not a
wicked priest's own. No creature is roused, no faction turns: who sees an altar defiled and what
they do about it is not in this design (§9, open).

## 7. Deeds

**One deed, the existing one.** Every altar Defile takes, old, spent, or living, is
`Deed::DedicatedDark` through `World::player_did`: alignment's `dedicated_evil` (−20) and the
priest's own god's `dedicated_dark` (the wicked base's +8). Consecrate's altar stays
`Deed::DedicatedHoly`. No table gains a key, no faith file changes. Each altar can be taken once
by one priest (afterwards it is their own side's), so the deed is bounded by the altars found.

**The church remembers.** When the altar taken was **living and named for a church**, the same
deed is also credited to that church's entry on the player, by that church's own table
(`World::please_faith(the altar's faith, deed)`, the hook `stranger_prayed` uses): the Mynster's
book reads `dedicated_dark` at the goodly base's −5, the Dark's reads `dedicated_holy` at the
wicked base's −5. Nothing reads another god's entry until conversion (piety §7.5), and it wanes
like any entry. A faith file may deepen it with its own key.

| The act | Alignment | The priest's own god | The altar's named church |
|---|---:|---:|---:|
| Defile an old or spent altar (a priest of the Dark) | −20 | +8 | none |
| Defile a living altar of the Mynster | −20 | +8 | the Mynster −5 |
| Defile a living unnamed hallowed altar | −20 | +8 | none (no name) |
| Consecrate Osrick's altar (a Mynster priest) | +20 | +10 | the Dark −5 |

## 8. Text, glow, wiki, Finnish

### 8.1 Text

All in `assets/lang/en/messages/classes.toml` beside Consecrate's, each translated into
`assets/lang/fi/` in the same PR. No line says a number.

| Key | English | When |
|---|---|---|
| talent `defile` name | Defile | the menu |
| talent description | "Work a dark rite for a minute at an old altar, a cold one, or a hallowed one (an ability, paid in mana): it becomes your god's, an unhallowed altar. Only a wicked god answers." | the menu, the talent list |
| `begin_to_defile` | "You lay your hands on the altar and begin the rite." | the rite begun |
| `altar_defiled` (role `faith`) | "The altar is the Dark's now." | done; Consecrate's `altar_consecrated` pattern |
| `altar_resists` | "The altar's light gutters, and something in it turns on you." | before the strike (§6.2), either rite |
| `nothing_to_defile` | "There is no altar here to defile." | refused free |
| `altar_stands_fast` | "This altar will not be turned." | a home or pilgrimage altar, either rite, refused free |
| `stop_the_rite`, `stop_rite_came` | "You break off the rite." / as Consecrate's with who came | interrupted |

Consecrate's own description gains the living unhallowed altar in slice F2. The Finnish name
proposed: **Häpäise** (the talent), "Alttari on nyt Pimeän." (the Dark's `altar_defiled`); the
slice's PR reviews the rest (`cargo xtask lang --check --strict fi`).

### 8.2 Glow and look

Nothing new is drawn. The altar's light becomes the priest's faith's `glow` (`altar_dark`,
`altar_weaver`, `altar_never_full`, `altar_reckoner`, `altar_old_scales`; the Howl's is the
unhallowed red, `altar_evil`), all in `lights.toml` since S3. Look mode names it "unhallowed
altar" with the faith's `altar_description`. Captures before and after on the PR for the owner's
visual review; no golden (a text snapshot and a dump see everything else).

### 8.3 Wiki and docs (each slice edits the homes of the facts it changes)

- Wiki: `altars-forges-springs.md` "Giving an altar to your faith" (both rites, which altars,
  the two that stand fast, the strike), `class-priest.md` (the ability), `alignment.md` and the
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
| D3 | **What gates it**: a band (a `max`, mirroring Consecrate's `min`), or the faith? | the faith's side: it works for a wicked faith whatever the band, as Communion reads the face; the standing is not asked |
| D4 | **In the menu for a goodly priest?** | no: listed only for a wicked faith |
| D5 | **Old and spent altars** | yes, exactly Consecrate's targets and search |
| D6 | **A living hallowed altar** (Osrick's kind of act) | yes, except a home altar and an altar with a pilgrimage |
| D7 | **Consecrate takes back a living unhallowed altar** (the lore's row 12) | yes, mirrored, with the same two exceptions |
| D8 | **Rooms and levels**: does Defile make a place unholy? | no: altars only (§5 names the smallest version if wanted) |
| D9 | **Cost** | Consecrate's: 15 mana, one minute, interruptible; no roll, no failure |
| D10 | **Backlash** | none at an old or spent altar; a living altar strikes once as it goes (one bane, never great), for either rite |
| D11 | **A hallowed god's anger** | that strike, and the named church's book (−5 by the existing `dedicated_dark`); no piety strike, nobody roused |
| D12 | **Deeds** | `Deed::DedicatedDark` for every altar Defile takes: alignment −20, the wicked base +8; no new deed, no new key |
| D13 | **Text and glow** | §8.1's lines; the faith's existing altar light; nothing new drawn |

Open, not blocking: whether people who see an altar defiled should react (default: no, until
conversion's design prices apostasy and holy war together); whether the Dark should prize the
rite as the Mynster prizes its own (`dedicated_dark = 10` in `060-dark.toml`; default: the base
+8 stands).

## 10. Slices

One PR each, in order; each green and playable alone. F1 starts from `main` after #2194 merges.

| # | PR | Behaviour change | Touches |
|---|---|---|---|
| **F1** | **Defile, old and spent altars** (D1–D5, D9, D12, D13): the talent and its effect, `ClassActive::Defile`, the rite under `keep_at`, the side gate and the menu listing, `DedicatedDark`; Consecrate's altar narrowed to a goodly faith if S5 did not; text, Finnish, wiki, docs | a wicked priest gives old and spent altars to their god | `assets/data/talents/defile.toml` (new), `classes/03-priest.toml`, `world/classes/defile.rs` (new; the altar search shared with `consecrate.rs`), one line each in `class_ability.rs` and `ability.rs`, `messages/classes.toml` |
| **F2** | **Living altars, both rites** (D6, D7, D10, D11): the other side's living altar as a target, the two exceptions and their line, the strike, the named church's book; Consecrate's description | Defile takes hallowed altars, Consecrate unhallowed ones; Osrick's altar can be taken back | `defile.rs`, `consecrate.rs`, `world/faith/altar.rs` (`altar_bane` shared), the wiki's and `docs/dev/faith.md`'s rows |

F2 needs piety P2 (the pilgrimage on the altar record) for its second exception; if F2 comes
first it exempts home altars only and P2 adds the pilgrimage's line.

Saves and determinism: a new talent effect and `Spent` variant, pinned to the version; the only
draw is F2's keyed bane. No golden changes (nothing new is drawn; the implementer greps the
manifest for the shrine scene as S5 did).

## 11. Tests

- **F1** (`world/classes/defile_tests.rs`): an old altar given to the Dark (record, side,
  terrain, glow, `dedicated_dark`, alignment falling, then own and nothing more to defile); a
  spent Mynster altar woken for the Weaver; a Mynster priest refused free and not offered the
  ability; a living hallowed altar refused in F1; interruption takes nothing; a Kind priestess
  of the Dark succeeds; a Dark priest's Consecrate finds no altar; saving mid-rite. A menu case
  in `ui/screen_snapshots.rs` (a Dark priest's Faith group). A replay with `use:defile`, created
  and verified, and a dump of the `rooms` layer showing `altar at (x, y): evil, dark`.
- **F2**: a living hallowed altar taken and the strike drawn (never great, the altar never
  spent or burst); a home altar and a pilgrimage altar refused free for both rites; the Mynster's
  entry written at a named altar and none at an unnamed one; a Mynster priest consecrates an
  altar placed `faith = "dark"`; the room lifted before the altar still holds.
