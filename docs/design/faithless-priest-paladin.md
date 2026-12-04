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
faith. Before #2810 everyone had a faith, so only alignment limited these powers. Five checks:

- `ClassActive::faith_bound` (`content/class.rs:754`) and its check in `Ability::unavailable`
  (`ability.rs:1233`). Without a faith it refuses the paladin's Smite and its three modes, Lay on
  hands, Holy radiance, Consecrate, Defile and Sanctuary ("you have no god yet").
- Holy wrath: `holy_wrathed` returns early without a faith (`world/classes/smite.rs:230`).
- Retribution: `me.faith?` (`smite.rs:298`).
- The rite: `rite_heard` (`rite.rs:163`) returns false without a faith, so Consecrate and Defile
  "do nothing" for the faithless even where they are held.

The good-and-evil binding is still in place. The holy gifts' talents carry
`alignment = { min = "kind" }` (`talents/smite.toml`, `lay_on_hands.toml`, `holy_radiance.toml`,
the three smite modes, `retribution.toml`). Below Kind, `World::answered`
(`world/classes/class_ability.rs:323`) makes them do nothing. Retribution checks its own bands
(`smite.rs:305`). This stays.

## 1. What a faithless priest or paladin can do

**Everything left in their level table** (the trim below). The first three faith checks are
removed, and the rite's moves to its altar half (below). Each power is then limited by alignment
only, as before #2810. There is no "Smite of the Dark": an evil
paladin's Smite goes unanswered, as it always has.

**Consecrate and Defile** are the one entangled case (`world/classes/rite.rs`). Each has a
**ground half** (lift an unholy room or level; curse the ground) and an **altar half** (make an
altar your church's). The altar half needs a church by its nature.

Today the faith decides which of the two a character holds (`TalentDef::held_for`,
`Actor::faith_side`, `rite.rs:146`). It would read the alignment band's side instead
(`Actor::band(content).side()`, `alignment.rs:162`): Consecrate for Kind or better, Defile for
Callous or worse, neither for Neutral. Three call sites change: `ability.rs:674`,
`world/classes/class.rs:134` and `perception/truth.rs:1341`.

**The gates move.** The ground half is limited by alignment only, through which rite is held. The
standing gate (`rite_heard`, `[rite] standing`) leaves `begin_rite` and guards the altar half
alone (`rite_altar`, `rite.rs:190`; `rite_question`, `:349`). A faithless character's rite has no
altar half.

**When alignment and faith are on opposite sides**, the altar half does nothing. For example, a
Callous priest of the Mynster holds Defile, but `altar_for` (`rite.rs:105`) returns `None` when the
rite's side is not the faith's. That priest has the ground half only, and Kind paladins of the Dark
likewise. What becomes of the altar half later is **Q1**.

**Sanctuary's look follows alignment.** `hallow()` picks dread or hallowed ground by the faith's
face (`prayer_face`, `world/classes/sanctuary.rs:151`). It would read the band's side instead:
dread for Callous or worse, hallowed otherwise. The rule is the same either way; only the look and
its line (`DREAD_SETTLES`, `GROUND_HALLOWED`) change.

## The trim

Each class ability is kept or removed, by this rule:

- **Keep** what works faithless with no change, or is sided by alignment already.
- **Remove** anything faith-entangled or overlapping.

| Ability | Class, level | Verdict |
|---|---|---|
| Mend, Blessing, Cure wounds, Renewal, Silence | priest 1–12 | keep: spells, never read faith |
| Rebuke, Benison | priest 18, 24 | keep: mana actives, no faith check |
| Sanctuary | priest 50 | keep: its look follows alignment (above) |
| **Communion** | priest 9 | **remove**: it reads the faith (a dark faith's prayers at half price in unholy places, `world/faith/dark_face.rs`). It is religion, and the priest's later prayer discount (below) replaces it |
| Consecrate, Defile | priest 9, paladin 12 | keep, sided by alignment; the altar half is Q1 |
| Smite and its three modes, Lay on hands, Retribution | paladin 1–50 | keep: alignment-banded already |
| Holy wrath | paladin 40 | keep, **banded Kind or better** (`alignment = { min = "kind" }`, checked as Retribution's are, `smite.rs:305`). Today an Evil paladin keeps it, which breaks "bound to good and evil" |
| Divine grace, Purity of body, Bulwark, Avatar | paladin | keep: plain passives, no faith |
| Blessing, Brand, Unbinding | paladin | keep: spells |
| **Holy radiance** | paladin 40 | **remove**: a light toggle with its own code (`class_ability.rs:244`, `world/creatures/unseen_light_tests.rs`) that overlaps Brand's light, the scroll of light, and Branding smite's mark |

**Removed:** 2 abilities with their code (slice 2). Removed powers may return later as god gifts.

## 2. Head start, and steering to faiths

**No head start, and no steering.** The class `piety` field went in #2810 and stays gone. The class
`faith` field ("holy" for the paladin, "any" for the priest, `classes/README.toml`) is removed too.
With it go:

- `NeedsFace`;
- `ClassDef::closed_by_faith` and `close_classes` (`content/faith.rs:443`);
- the class parameter of `Content::faiths_open` (`content/faith.rs:494`); `convert::takes_in` stops
  looking the class up.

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
- 2 faith checks in `smite.rs`, and the rite's faith gate on its ground half;
- 2 abilities and their code (the trim).

**Added:** nothing new. The rite's side and Sanctuary's look read the band instead of the faith,
and Holy wrath reuses Retribution's band check.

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

1. **Faith-free powers.** Remove `faith_bound` and its check and the two `smite.rs` checks. Give
   Holy wrath its Kind band, reusing Retribution's check (and `TalentEffect::band_gated`). Rewrite
   the faithless cases #2810 added (`convert_tests::the_faith_bound_gifts_wait_for_a_faith`, and
   the others). Red tests:
   - `a_faithless_paladin_smites_and_lays_on_hands`: a Kind faithless paladin's Smite hits with
     its bonus and spends zeal.
   - `retribution_answers_the_faithless`.
   - `holy_wrath_falls_only_for_the_kind`: a Kind faithless paladin's blow on the unholy carries
     the die, and an Evil paladin of the Mynster's does not.
   - The existing below-Kind "unanswered" cases stay green, as the guard.

   Wiki: `class-paladin.md`, `prayer.md`.
2. **The trim, code and all.** For Communion, remove:
   - its talent;
   - `FaithEffect::Communion` and `FaithMods::communion` (`talent/faith.rs`);
   - `World::communes`, and the prayer and worship in unholy places
     (`world/faith/dark_face.rs`, `pray.rs`, `worship.rs`);
   - the drain sparing (`world/fixtures/rooms.rs:96`);
   - its entry in `TalentEffect::band_gated` (`content/talent.rs:488`; Retribution's and Holy
     wrath's stay).

   For Holy radiance, remove:
   - its talent, `FaithEffect::Radiance` and `ClassActive::HolyRadiance`;
   - `UNANSWERED_RADIANCE`;
   - its tests (`unseen_light_tests.rs`, `alignment_tests.rs`);
   - its place in `tests/action_fuzz.rs:105` and `docs/dev/cli.md`.

   Both go from the en and fi language files and from the data comments
   (`talents/README.toml`, `prayer.toml`, `piety.toml`, `03-priest.toml`). They also go from
   `docs/dev/prayer.md`, `piety.md` and `progression.md`, and from the wiki: `prayer.md`'s
   Communion section, `piety.md`, `altars-forges-springs.md` and `TERMS.md`.

   Red test: `the_paladin_and_priest_tables_hold_no_removed_ability`, a content test over
   `classes/03-priest.toml` and `06-paladin.toml`. Run `cargo xtask wiki` for the talent tables.
3. **The rite and Sanctuary by alignment.** `held_for` reads the band's side. The standing gate
   moves from `begin_rite` to the altar half. Sanctuary's look reads the band. Red tests, each with
   the band and the faith on opposite sides, so they fail on main and show the band winning:
   - `a_faithless_kind_priest_lifts_an_unholy_room`;
   - `a_callous_priest_of_the_mynster_holds_defile_not_consecrate`, and its Defile curses the
     ground but takes no altar;
   - `a_neutral_priest_of_the_mynster_holds_neither_rite` (or its Q3 alternative);
   - `a_callous_priests_sanctuary_is_dread_ground`, with a holy faith;
   - for Q1, `a_faithless_priest_cannot_take_an_altar` (option a) or `no_rite_takes_an_altar`
     (option b).

   Docs: `docs/dev/faith.md` "The rite", `rite.rs`'s and `sanctuary.rs`'s module docs. Wiki:
   `class-priest.md`.
4. **No class in faith.** Remove the class `faith` field, `NeedsFace`, `closed_by_faith`,
   `close_classes` and the class parameter of `faiths_open`. `takes_in` stops looking up the class.
   Rewrite these:
   - `convert_tests::an_altar_of_a_faith_closed_to_them_refuses_free`, as a race case;
   - `character.rs`'s `a_class_its_peoples_faith_fails_is_closed_to_them` (lines 1232–1260), which
     asserts that no goblin or lizardfolk is a priest and loops over `needs_face`;
   - `heresy.rs`'s docs;
   - `xtask/src/wiki/character.rs`.

   Red tests:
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
  neither rite. Most priest races start Neutral (the priest has no class `alignment`).
  - (a) Neutral holds neither rite.
  - (b) Neutral holds Consecrate.

  Either way the rite follows the band live, so it comes and goes as the band moves.
  **No recommendation:** it is the owner's reading of "bound to good and evil".
