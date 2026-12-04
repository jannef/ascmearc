# Ascmearc — The faithless priest and paladin: gifts of a god, a head start at the altar

Design document for the owner's review (#2811, 2026-12-04), written against `origin/main` at
a2f1af4bd, after #2810 (PR #2892: every character starts faithless) and assuming the piety scale
of #2812 (PR #2915: −200 … 0 … 5000; Favoured from 250, Blessed 750, Exalted 1750, Chosen 3250).
Part of epic #2791 (classes enhance shared systems; the thief, `docs/design/thief.md`, is the
model). Nothing here is built; §9 cuts it into slices. Every number is data, hidden in the game,
and stated in the wiki.

**The owner** (2026-12-04, #2810): "for now they start faithless, but we need to think about it".
The faithless start stays. This design answers what the priest and the paladin do before an
altar, whether they get a head start, how their faith-bound powers become a shared system, and
what a faith their class does not fit does to them.

## Contents

1. Summary
2. What is true today
3. Before the altar
4. The head start
5. The gods' gifts: one shared rule
6. A faith the class does not fit
7. Backgrounds
8. Data, language, wiki, docs
9. Build slices
10. Open questions for the owner

## 1. Summary

| Piece | Today (#2810) | Proposed |
|---|---|---|
| The start | Faithless, every class | **Unchanged** |
| Before an altar | Priest: spells work, nothing faith-bound before level 9. Paladin: Smite and Lay on hands refused, so a fighter with no class actives | The same, plus Pray's description says how to take up a faith (§3), and the elf, dwarf and gnome paladins get an altar near the start (§3.3) |
| Head start | None: every score starts at 0 | **At the altar, not at the start**: the faithless priest who takes up a faith starts its score at 200, the paladin at 100. A class's `piety`, read once, by the take-up only (§4) |
| Faith-bound powers | A hard-coded list (`ClassActive::faith_bound`), the priest's and paladin's alone | **Gifts of a god**: one talent field, `gift = "<standing>"`, beside the built `side`. Anyone with a faith of the gift's side is given it when their standing with their god first reaches that band. The priest and paladin **enhance** it: their level tables give the same talents by level, at any standing (§5) |
| A faith the class does not fit | Refused at the altar ("This god will not take you in."); goblin and lizardfolk priests closed | **Taken in.** The gifts follow the faith's side: a paladin of the Dark holds no holy gift, a priest of the Big Ones no rite. The class's `faith` field and `closed_by_faith` go (§6) |
| Backgrounds | — | Always faithless; a head start belongs to the class (later the background) and is paid at the altar (§7) |

## 2. What is true today

Checked against code and data at a2f1af4bd.

| Fact | Where |
|---|---|
| Every run begins faithless; `World::begin` writes `Actor::faith: None` | `docs/dev/faith.md` "The rule" |
| Praying at a living altar of a faith open to the player takes it up for a cast's time; a closed one is refused free | `world/faith/convert.rs` (`take_up`, `convert`, `takes_in`) |
| Open faiths: the race's own and its `faiths`, filtered by the class's `faith` (`NeedsFace`: paladin `holy`, priest `any` = holy or dark) | `Content::faiths_open` in `content/faith.rs`; `classes/03-priest.toml`, `06-paladin.toml` |
| A class the race's own faith fails is closed (no goblin priest: the Big Ones; no lizardfolk priest: the Frogs Beyond) | `close_classes`, `ClassDef::closed_by_faith` |
| Faith-bound actives (Smite and its three modes, Lay on hands, Holy radiance, Consecrate, Defile, Sanctuary) are refused free while faithless: "You cannot: you have no god yet." | `ClassActive::faith_bound` (`content/class.rs`), `ability.rs` (`Unavailable::Faithless`) |
| Retribution and Holy wrath do nothing while faithless | `world/classes/smite.rs` (`by.faith.is_none()`, `me.faith?`) |
| The rite is held only while the faith is of its side, and unlisted otherwise | `TalentDef::side`, `held_for` (`content/talent.rs`); `consecrate.toml` `side = "good"`, `defile.toml` `side = "evil"` |
| Smite, its modes, Lay on hands and Holy radiance also carry an alignment band (`{ min = "kind" }`): outside it they are used and do nothing | the talent files; `World::answered` (`world/classes/class_ability.rs`) |
| The priest's levels 1–8 are spells (Mend 1, Blessing and Cure wounds 3), which work faithless | `classes/03-priest.toml`; `talents/mend.toml` (`kind = "spell"`) |
| The paladin's level 1 is Smite and Lay on hands; nothing else until Divine grace and Blessing at 6 | `classes/06-paladin.toml` |
| No class piety: #2810 removed the priest's 20 and the paladin's 40 | `docs/dev/piety.md` "The rules" |
| An answered prayer costs `least = 50` piety (or 5 %); worship gives 10 a day, capped at 100 | `data/prayer.toml`, `data/piety.toml` |
| Fixed altars: the Mynster's in Cēaptūn (home), Līctūn and two of its crypt floors, the sunken crypt vault; the Glimmering's in Gimmwīc (Dēopgang's 11th floor); the Dark's in the unhallowed chapel vault and Fennmynster below depth 4. Everything else is the free roll (one in thirteen generated altars for each faith) | `levels/*.toml`, `vaults/*.toml`, `data/dungeons/*.toml`, `data/altars.toml` |
| The level-up table grants a talent at a level; the oath tree grants talents as a count reaches a band (a precedent for granting by a score) | `World::grant_class`; `talents/trees/190-oath.toml` |
| Piety's band notes are pushed in one place | `World::set_piety` (`world/faith/piety.rs`) |

## 3. Before the altar

### 3.1 The priest

Nothing is missing. The priest's first eight levels are spells paid in mana (Mend, Blessing,
Cure wounds), a mace and buckler, Heal and Knowledge. Its faith-bound talents start at level 9
(Consecrate, Defile, Communion) and 50 (Sanctuary). A faithless priest plays as it did with a
faith, minus Pray, which every faithless character lacks.

### 3.2 The paladin

The paladin loses its two level-1 actives until it kneels. What carries it meanwhile is shared
and already there: long sword and small shield, hardened leathers, iron helm, gauntlets, Long
blades 20, Shield bash 10, Intimidate. That is a sound fighter for the walk to an altar. Nothing
new is added to the class: the fix is that the altar is near (§3.3) and that the game says how
to take up a faith.

### 3.3 Finding the altar

For four of the paladin's seven races the Mynster is near: Cēaptūn is a short walk east of the
start, and the Mynster is open to the human, the half-elf, the halfling and the half-orc. Three
are not:

| Race (paladin) | Open faiths | Nearest fixed altar today |
|---|---|---|
| Elf | the Elder Light | none: the free roll only |
| Dwarf | the Spark, the Glimmering | Gimmwīc, Dēopgang's 11th floor |
| Gnome | the Glimmering, the Spark | Gimmwīc, Dēopgang's 11th floor |

Proposed: **one fixed altar each for the Elder Light and the Spark in a hand-made level of the
first hours** (suggested: the Elder Light's at the wood's edge in Holtwīc, the Spark's in
Cēaptūn; the slice's PR shows the places). This is content, not a rule: the gnome reaches the
Spark (it is open to them), so two altars cover all three races.

Priests of the dark races (drow, kobold, duergar, ratfolk) are left to the free roll and the
unhallowed altars of Fyrdelf, Dēopgang and Ūtgang. Their faith-bound talents start at level 9,
so the wait costs them nothing early.

### 3.4 Saying how

Pray's description, while faithless, becomes one line of data shared by everyone:
"You have no god yet. Pray at an altar to take up its faith." (`prayer:faithless.description`,
en and fi). The refusal reason ("you have no god yet") is unchanged. Beside an altar, the built
`altar_take_up` / `altar_closed` descriptions stand. The class pages in the wiki name, per race,
the faiths open to it and where their fixed altars are (generated, §8).

## 4. The head start

**The priest and paladin get a head start, paid when they first take up a faith**, not at the
start. The class's `piety` (back in the class files, new meaning) is the score written for the
faith taken up by the faithless (`World::take_up`), in place of the 0 it writes now. It is read
once, because no one becomes faithless again. Heresy's conversion writes the score as it stands,
as built: a head start there would reward changing gods. The dev action `profess:ID` stays as it
is.

| Class | `piety` | What it buys |
|---|---:|---|
| Priest | 200 | Five answered prayers (at 200, 150, 100, 50 and 0) before the god falls silent, against one for anyone else; and the road to Favoured (250) is short |
| Paladin | 100 | Three answered prayers (at 100, 50 and 0) before the god falls silent (a prayer costs 50; a prayer is answered from 0, Unheard starts at −1) |
| Every other class | 0 | As now (the field defaults to 0) |

Why these numbers: the priest's identity is prayer, so its head start is in prayer. The
paladin's identity is the smite, which its level table gives at once (§5.3), so its head start
is small. Both stay below Favoured (250), the first gift band (§5.2): at 250 a holy priest
would be given Smite and Lay on hands at the altar, and the priest stays weak in a fight
(`docs/design/priest.md`). No class steers toward a faith: the head start counts for any faith
taken up.

## 5. The gods' gifts: one shared rule

### 5.1 The rule

A talent may be a **gift**: its file says `gift = "<standing>"` (a band id of `piety.toml`).
Together with the built `side` (`"good"`, `"evil"`, or none):

1. **Given**: anyone whose faith is of the gift's side (any faith when it has no side) is given
   the talent the first time their standing with their god reaches `gift` or better: at a band
   crossing (`World::set_piety`, where the band note is pushed) and when a faith is taken up or
   changed (`World::convert`, so a head start at or above a gift's band gives it at once). It is
   added to the actor's talents as a granted talent of a new tree, `gift` ("What your god has
   given you."), and said: "Your god gives you {talent}." (`faith.gift_given`, en and fi; a
   faith may say it its own way in `[faith.words]`).
2. **Kept**: once given, it stays taken. A standing that falls does not take it back (the bands
   of favour already answer for that in prayer).
3. **Held** (built, `TalentDef::held_for`, extended to passives): only while the faith is of
   its side. A conversion to the other side keeps it taken and stops it, as the rite does now.
   Passives (Retribution, Holy wrath, Communion) do nothing then: `talent_mods` skips a talent
   not held.
4. **Faithless**: a gift the player has taken (only the class route gives one before a faith,
   §5.3) is listed and refused free with the reason "you have no god yet"; its passive does
   nothing. A faith of another side: not listed (as the rite is now). This replaces
   `ClassActive::faith_bound` and the two `faith.is_none()` checks in `smite.rs`: a talent with
   a `side` or a `gift` is faith-bound, and nothing else is.

The alignment bands the holy gifts carry (`{ min = "kind" }`) stay as built: another gate,
shared already, and not this design's.

### 5.2 The rows

Every faith-bound talent of #2810, as data (the talent files):

| Talent | `side` | `gift` (everyone) | Class route (level table, kept) |
|---|---|---|---|
| Smite (brings the zeal pool) | good | favoured | paladin 1 |
| Lay on hands | good | favoured | paladin 1 |
| Branding smite | good | blessed | paladin 12 |
| Holy radiance | good | blessed | paladin 40 |
| Retribution | good | exalted | paladin 25 |
| Wrathful smite | good | exalted | paladin 32 |
| Holy wrath | good | exalted | paladin 40 |
| Banishing smite | good | chosen | paladin 50 |
| Avatar | good | chosen | paladin 60 |
| Consecrate | good (built) | blessed | priest 9, paladin 12 |
| Defile | evil (built) | blessed | priest 9 |
| Communion with the dark | evil | blessed | priest 9 |
| Sanctuary | none (any faith) | chosen | priest 50 |

So a thief of the Mynster who climbs to Favoured smites with zeal, and one of the Howl who
reaches Blessed may Defile. Zealot (Grit, `needs.talents = ["smite"]`) and the Oath unique read
the talent, so they open to anyone given Smite. The rows are a starting point: #2796 (priest) and
#2799 (paladin) may move a row, and the piety retune after #2812 may move the bands.

### 5.3 What the classes enhance

| Class | Enhancement | Like the thief's |
|---|---|---|
| Paladin | Its level table gives the holy gifts **by level, at any standing**, from the day it takes up a holy faith; everyone else waits on piety. The head start of 100 | "a better starting rank" |
| Priest | Its level table gives the rite, Communion and Sanctuary by level. The head start of 200 | "a cheaper version" (prayer) |

No mechanic is the class's alone: every talent above is reachable by anyone of a faith of its
side, and zeal is everyone's who is given Smite.

## 6. A faith the class does not fit

Proposed: **the class no longer closes a faith.** The class files' `faith` field
(`NeedsFace`), `ClassDef::closed_by_faith` and `close_classes` go. `faiths_open(race)` is the
race's own and its `faiths`, for every class; take-up and heresy read it. What a faith gives
follows from §5's `side`, so a misfit is not refused, it simply holds less:

| Faith taken | Priest holds (faith-bound) | Paladin holds (faith-bound) |
|---|---|---|
| Holy (good side: the five Light churches) | Consecrate, Sanctuary | every holy gift by level |
| Dark (evil side: the Dark and the five dark ones) | Defile, Communion, Sanctuary | none: the holy gifts are taken but **not held**; a fallen knight, a fighter with spells |
| No side, alien (the Big Ones, the Frogs Beyond) | Sanctuary only (and the Frogs never answer) | nothing |

Who can reach which, with the shipped races: a human paladin may take up the Dark (the human's
`faiths`), a half-orc paladin the Howl; the goblin and lizardfolk become possible priests (their
own faiths are of no side); no paladin race has a faith of no side. Spells, Divine grace,
Purity of body, Bulwark, Blessing, Brand and Unbinding are not faith-bound and work under any
faith or none. The paladin's `races_not` is untouched (race limits are #2807's).

Heresy: a paladin at the other side's altar now converts like anyone (built today: "none ... for
a paladin", because no dark church was open to it). Its holy gifts then stop, and it may later
heresy back.

Why not refuse: refusing is a class-only rule on a shared system. Letting the gifts follow the
side is the same rule for everyone, and the paladin's choice to fall is a real one.

## 7. Backgrounds

Every character starts faithless, whatever the class or background; no background names a
faith. The background story may still speak of a minster (`temple_years`, `sent`): a building,
not a creed (#2810). When classes become backgrounds (0.29.0), a head start moves with the
`piety` field and is still paid at the altar.

## 8. Data, language, wiki, docs

- **Data**: `classes/03-priest.toml` `piety = 200`, `06-paladin.toml` `piety = 100`
  (`classes/README.toml` documents the field: written when the faithless take up a faith);
  the class `faith` field removed; `gift` and `side` on the talent files of §5.2
  (`talents/README.toml` documents `gift`); the `gift` tree (`talents/trees/`); two fixed
  altars (§3.3).
- **Language** (en and fi): `prayer:faithless.description`; `faith.gift_given`; the tree's
  name and description.
- **Wiki**: `prayer.md` and `piety.md` (the head start, the gifts by standing), a generated
  table of the gifts (`xtask/src/wiki/faiths.rs`: talent, side, standing), `class-priest.md`
  and `class-paladin.md` (the class route, the head start, what a misfit faith holds),
  `altars-forges-springs.md` "Taking up a faith" (no class refusal), the generated piety start
  table (now 200 and 100), `TERMS.md` (gift).
- **Docs**: `docs/dev/faith.md` ("The rule", "Taking up a faith", "Heresy"), `docs/dev/piety.md`
  (the head start, the gifts), `docs/dev/prayer.md`, the spec sections they name.
- **Saves**: pinned to the version, no shim.

## 9. Build slices

Each slice is one PR, test-first (`ops/agents/rules.md` "Test first"). S2 comes before S3 and
S4; S1, S5 and S6 stand alone. S1 needs #2915 merged (its numbers are on that scale).

| Slice | What | Red test (fails on main) |
|---|---|---|
| **S1** The head start | Class `piety`, written by `World::take_up` for the faithless; not by heresy or `profess` | `convert_tests::a_priest_takes_up_a_faith_at_their_class_piety` (score 0, wanted 200) and `…a_paladin_…` (0, wanted 100); `heresy_tests::a_conversion_gives_no_head_start`. Replaces `a_priest_or_paladin_converts_with_no_head_start`, whose premise this design changes |
| **S2** Faith-bound by data | `side = "good"` on the holy gifts, `"evil"` on Communion; faith-bound = has `side` or `gift`; `ClassActive::faith_bound` and the `faith.is_none()` checks go; `talent_mods` skips a talent not held; faithless lists and refuses (§5.1.4) | `class_active_tests::a_holy_gift_is_not_had_under_a_dark_faith`: a paladin with `profess:dark` still has Smite today; `smite_tests::retribution_is_silent_under_a_dark_faith` (it strikes today) |
| **S3** Gifts by standing | The `gift` field and tree; given at a band crossing and at conversion; kept; said | `gift_tests::a_thief_of_the_mynster_is_given_smite_at_favoured` (no Smite today); `…a_gift_stays_when_the_standing_falls`; `…a_head_start_at_a_gifts_band_gives_it_at_the_altar`; a replay with `piety:` rising, created and verified |
| **S4** No class closes a faith | Remove the class `faith`, `NeedsFace`, `closed_by_faith`; `faiths_open(race)`; heresy converts a paladin | `convert_tests::a_human_paladin_takes_up_the_dark_and_holds_no_holy_gift` (refused today); `heresy_tests::a_paladin_converts_at_the_other_sides_altar`; `character.rs` goblin priest allowed (refused today). Changes `chargen_screen.rs::a_class_their_peoples_faith_fails_is_not_offered`, whose premise goes |
| **S5** Saying how | Pray's faithless description | Text only (not test-first): a text snapshot case in `ui/screen_snapshots.rs`, `abilities-faithless` |
| **S6** Near altars | The Elder Light's and the Spark's fixed altars | `content` test `every_paladin_race_has_an_open_faiths_altar_off_the_dungeons`: fails today for the elf, the dwarf and the gnome |

## 10. Open questions for the owner

1. **The head start: priest 200, paladin 100, paid at the first altar?**
   Recommendation: yes, as §4.
2. **Should a class stop closing faiths (§6)?** That lets a human paladin take up the Dark and
   lose its holy gifts, a paladin turn heretic, and opens the goblin and lizardfolk priests.
   Recommendation: yes. It is the one rule for everyone that #2791 asks for, and it removes code.
3. **Once given, does a gift stay when the standing falls (§5.1.2)?** Recommendation: yes,
   kept while the faith's side holds. Taking it back would make every price paid in prayer cost
   a power too.
4. **Two fixed altars near the start, the Elder Light's (Holtwīc) and the Spark's (Cēaptūn)
   (§3.3)?** Recommendation: yes. Otherwise an elf paladin may play a whole run without Smite.
