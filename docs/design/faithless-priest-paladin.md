# The faithless priest and paladin (#2811)

Status: draft for the owner's approval (merging this PR approves it). Part of #2791. A rewrite:
the first draft added a gift system nobody asked for and was rejected.

**Direction (the owner, 2026-12-04):** "just make all baseline abilities work regardless of
faith. we go back to abilities being bound to good and evil. we will move religion specific stuff
into gifts from god open to all classes. Basically we want to redesign stuff out of classes, not
make them more convoluted. remember our goal. classes as backgrounds much like DCSS." And: "paladin
and priest might have a little too many abilities in their classes going forward. we can just let
them be whatever and remove troublesome ones."

This design removes code. Faith becomes a choice any character makes at an altar, and the class
has no part in it.

## What #2810 added, and what this takes back

#2810 (`957b0a523`) made everyone start faithless. To do that it tied four powers to having a
faith. Before #2810 everyone had a faith, so only alignment limited these powers:

- `ClassActive::faith_bound` (`content/class.rs:754`) and its check in `Ability::unavailable`
  (`ability.rs:1233`). Without a faith it refuses the paladin's Smite and its three modes, Lay on
  hands, Holy radiance, Consecrate, Defile and Sanctuary ("you have no god yet").
- Holy wrath: `holy_wrathed` returns early without a faith (`world/classes/smite.rs:230`).
- Retribution: `me.faith?` (`smite.rs:298`).

The good-and-evil binding is still in place. The holy gifts' talents carry
`alignment = { min = "kind" }` (`talents/smite.toml`, `lay_on_hands.toml`, `holy_radiance.toml`,
the three smite modes, `retribution.toml`). Below Kind, `World::answered`
(`world/classes/class_ability.rs:323`) makes them do nothing. Retribution checks its own bands
(`smite.rs:305`). This stays.

## 1. What a faithless priest or paladin can do

**Everything left in their level table** (the trim below). Remove the four faith checks. Each
power is then limited by alignment only, as before #2810. There is no "Smite of the Dark": an evil
paladin's Smite goes unanswered, as it always has.

**Consecrate and Defile** are the one entangled case (`world/classes/rite.rs`). Each has a
**ground half** (lift an unholy room or level; curse the ground) and an **altar half** (make an
altar your church's). The altar half needs a church by its nature.

Today the faith decides which of the two a character holds (`TalentDef::held_for`,
`Actor::faith_side`, `rite.rs:146`). It would read the alignment band's side instead
(`Actor::band(content).side()`, `alignment.rs:162`): Consecrate for Kind or better, Defile for
Callous or worse, neither for Neutral. Three call sites change: `ability.rs:674`,
`world/classes/class.rs:134` and `perception/truth.rs:1341`.

What becomes of the altar half is **Q1**.

## The trim

Each class ability is kept or removed, by this rule:

- **Keep** what works faithless with no change, or is sided by alignment already.
- **Remove** anything faith-entangled or overlapping.

| Ability | Class, level | Verdict |
|---|---|---|
| Mend, Blessing, Cure wounds, Renewal, Silence | priest 1–12 | keep: spells, never read faith |
| Rebuke, Benison | priest 18, 24 | keep: mana actives, no faith check |
| Sanctuary | priest 50 | keep: only `faith_bound` tied it to faith |
| **Communion** | priest 9 | **remove**: it reads the faith (a dark faith's prayers at half price in unholy places, `world/faith/dark_face.rs`). It is religion, and the priest's later prayer discount (below) replaces it |
| Consecrate, Defile | priest 9, paladin 12 | keep, sided by alignment; the altar half is Q1 |
| Smite and its three modes, Lay on hands, Retribution | paladin 1–50 | keep: alignment-banded already |
| Divine grace, Bulwark, Avatar, Holy wrath | paladin | keep: plain passives (Holy wrath falls on the unholy, as before #2810) |
| Blessing, Brand, Unbinding | paladin | keep: spells |
| **Purity of body** | paladin 18 | **remove from the paladin**: it overlaps Divine grace (disease). The ascetic keeps it (`classes/05-ascetic.toml:39`) |
| **Holy radiance** | paladin 40 | **remove**: a light toggle with its own code (`class_ability.rs:244`, `world/creatures/unseen_light_tests.rs`) that overlaps Brand's light, the scroll of light, and Branding smite's mark |

**Removed:** 3 abilities. Communion's talent, Holy radiance's talent and its `ClassActive`
variant go; Purity of body loses only its paladin row. Removed powers may return later as god
gifts.

## 2. Head start, and steering to faiths

**No head start, and no steering.** The class `piety` field went in #2810 and stays gone. The class
`faith` field ("holy" for the paladin, "any" for the priest, `classes/README.toml`) is removed too.
With it go:

- `NeedsFace`;
- `ClassDef::closed_by_faith` and `close_classes` (`content/faith.rs:443`);
- the class argument of `Content::faiths_open` and `convert::takes_in`.

Each race then decides what its characters may take up (`races.toml` `faith` and `faiths`), as for
every class. Two things follow:

- A paladin may take up the Dark where their race allows it, and their Smite still answers only
  to a Kind heart.
- The goblin and the lizardfolk can be priests again (**Q2**).

**Removed:**

- 1 class field;
- 1 type;
- 1 generated field and its fill;
- 1 parameter in two functions;
- `faith_bound` and its check;
- 2 faith checks in `smite.rs`;
- 3 abilities (the trim).

**Added:** nothing. The rite's side reads the band instead of the faith.

## 3. May a background start with a faith?

**No.** Everyone starts faithless (#2810). A faith is taken up by Pray at an altar, and only there.
Background chapters (`data/background/`) have no faith effect, and none is added.

## 4. Pointing them at an altar

**No change.** No class power waits for a faith now, so the priest and the paladin need no push.
What exists already:

- Pray is listed for everyone, greyed for the faithless.
- Beside an altar they may take up, Pray says "To pray here is to take up this god's faith."
  (`fixtures.altar_take_up`).
- Cēaptūn (`levels/ceaptun.toml:82`) and Līctūn's chapel (`levels/lictun.toml:91`) have the
  Mynster's altars.

The elf, dwarf and gnome altar gap is still real:

- No fixed altar is the Elder Light's or the Spark's.
- The Glimmering's is only at Gimmwīc, Dēopgang's bottom (depth 11).
- Each generated altar is any one faith's one time in thirteen (`altars.toml`).

It is now a gap in prayer for those races, not in a class. It belongs to the gifts design, not to
#2811.

## Later (named, not designed)

- **Gifts from a god**, open to all classes: the religion-specific powers. Candidates are the
  rite's altar half (if Q1 moves it), Communion, Holy radiance, and anything else that reads
  `Actor::faith`.
- **The class enhancers of the shared religion system** (#2791), designed with the gifts:
  - the priest's prayers cost less, so asking for interventions delays gifts less;
  - the paladin gains piety some percent faster.

## Build slices

1. **Faith-free powers.** Remove `faith_bound` and its check and the two `smite.rs` checks. Rewrite
   the faithless cases #2810 added (`convert_tests::the_faith_bound_gifts_wait_for_a_faith`, and
   the others). Red tests:
   - `a_faithless_paladin_smites_and_lays_on_hands`: a Kind faithless paladin's Smite hits with
     its bonus and spends zeal.
   - `holy_wrath_and_retribution_answer_the_faithless`.
   - The existing below-Kind "unanswered" cases stay green, as the guard.

   Wiki: `class-paladin.md`, `prayer.md`.
2. **The trim.** Remove Communion and Holy radiance (their talents, `ClassActive::HolyRadiance`,
   their language keys in en and fi, and their tests) and the paladin's Purity of body row. Red
   test: `the_paladin_and_priest_tables_hold_no_removed_ability`, a content test over
   `classes/03-priest.toml` and `06-paladin.toml`. Wiki: the class pages and the generated
   talent tables (`cargo xtask wiki`).
3. **The rite by alignment.** `held_for` reads the band's side. Red tests:
   - `a_faithless_kind_priest_lifts_an_unholy_room`;
   - `a_callous_priest_holds_defile_not_consecrate`;
   - `a_neutral_priest_holds_neither_rite`;
   - for Q1, `a_faithless_priest_cannot_take_an_altar` (option a) or `no_rite_takes_an_altar`
     (option b).

   Docs: `docs/dev/faith.md` "The rite", `rite.rs`'s module docs. Wiki: `class-priest.md`.
4. **No class in faith.** Remove the class `faith` field, `NeedsFace`, `closed_by_faith`,
   `close_classes`, and the class argument of `faiths_open` and `takes_in`. Rewrite
   `convert_tests::an_altar_of_a_faith_closed_to_them_refuses_free` as a race case, and update
   `heresy.rs`'s docs and `xtask/src/wiki/character.rs`. Red tests:
   - `a_human_paladin_takes_up_the_dark`;
   - `a_goblin_may_be_a_priest`.

   Docs: `classes/README.toml`, `docs/dev/faith.md`. Wiki: `character.md`.

Order: 1 first; 2, 3 and 4 in any order after it. No piety number changes (#2915).

## Open questions for the owner

- **Q1. The rite's altar half.** Making an altar your church's is religion, and needs a faith.
  - (a) Keep it in Consecrate and Defile for those with a faith, behind today's standing gate.
    The faithless get the ground half only. No content is lost.
  - (b) Remove it now. The rite becomes ground-only; `altar_for`, the rite's altar rows, their
    strain and wrath go. Converting an altar returns as a god gift later.

  **Recommendation: (a)** until the gifts design lands, then move it. It is the owner's earlier
  "Consecrate and Defile as they are", and nothing is lost in between.
- **Q2. The goblin and lizardfolk priest.** This follows from removing `close_classes`.
  **Recommendation: accept it**, since a class is a background, not a creed. Otherwise add both
  to the priest's `races_not`, which is one line of data.
- **Q3. The Neutral character's rite.** With the side read from alignment, a Neutral priest holds
  neither rite, and a human priest starts Neutral (the priest has no class `alignment`).
  **Recommendation: accept it**, since it is "bound to good and evil" taken literally, and deeds
  move a priest off Neutral before level 9. The alternative is that Neutral holds Consecrate.
