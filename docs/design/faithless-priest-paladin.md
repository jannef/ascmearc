# The faithless priest and paladin (#2811)

**Built; this file is history.** Current behaviour is in spec §12 "The character" and
`docs/dev/faith.md`, `docs/dev/alignment.md` (#2924, #2925, #2926, #2927). Part of #2791.

This design removes code. Faith becomes a choice any character makes at an altar, and the class
plays no part in it. A power that needs a side is bound to the sign of the character's alignment,
never to their faith.

## Owner decisions (2026-12-04)

- **Direction:** "just make all baseline abilities work regardless of faith. we go back to
  abilities being bound to good and evil. we will move religion specific stuff into gifts from god
  open to all classes. Basically we want to redesign stuff out of classes, not make them more
  convoluted. remember our goal. classes as backgrounds much like DCSS."
- **Trim:** "paladin and priest might have a little too many abilities in their classes going
  forward. we can just let them be whatever and remove troublesome ones. then we later give them
  something that lets them be better at religion for example. Priest gets discount on prayers (ie,
  delay gifts less by asking interventions) and paladins might have accelerated piety gain by
  some %"
- **The rite's altars:** "actually.. just make those altars faithless. that could be funny.
  perhaps we add some way to defy all gods later."
- **Goblin and lizardfolk priests:** "sure who cares. We will later design entry requirements per
  faith."
- **Good and evil:** "good or evil here for those abilities mean even one point leaning". Then
  "Make both move alignment by small amount if they do not already. problem solved, they are now
  good or evil." Then "actually, fuck it. let's be consistent. exactly 0 alignment gets neither."

## What #2810 added, and what this takes back

#2810 (`957b0a523`) made everyone start faithless. To do that it tied powers to having a faith,
through five checks. Before it, everyone had a faith, and only alignment limited these powers.

- `ClassActive::faith_bound` (`content/class.rs:754`) and its check (`ability.rs:1233`). Without a
  faith they refuse:
  - Smite and its three modes;
  - Lay on hands;
  - Holy radiance;
  - Consecrate and Defile;
  - Sanctuary.
- Holy wrath (`world/classes/smite.rs:230`) and Retribution (`smite.rs:298`): a `faith` check
  each.
- The rite's gate `rite_heard` (`rite.rs:163`).

All five go.

## The rule: the sign of alignment

A sided power is **good** for an alignment score of 1 or more and **evil** for −1 or less.
Exactly 0 holds neither.

Today two mechanisms express a side:

- **Bands, through a talent's `alignment`.** Seven talents carry
  `alignment = { min = "kind" }`, which needs a score of 150 or more:
  - Smite and its three modes;
  - Lay on hands;
  - Holy radiance;
  - Retribution.

  Below that, `World::answered` (`class_ability.rs:323`) makes the active do nothing, and
  Retribution looks up its own bands (`smite.rs:305`).
- **The faith's side, through a talent's `side`.** Consecrate and Defile carry `side`, checked
  by `TalentDef::held_for`.

**Smallest change: one mechanism.**

- `held_for` reads the sign of the score instead of the faith's side. A new helper,
  `Actor::leans(side)` (≥ 1 good, ≤ −1 evil), replaces `Actor::faith_side`. Its three readers
  change: `ability.rs:674`, `world/classes/class.rs:134` and `perception/truth.rs:1341`.
- Without the alignment rules there is no score, and every sided talent is held, as `answered`
  treats them today.
- The seven `alignment = { min = "kind" }` talents become `side = "good"`, and Holy wrath gets one
  too. Today an Evil paladin keeps Holy wrath.
- These go:
  - the talent's `alignment` field;
  - `World::answered` and `unanswered` and their `UNANSWERED_*` lines;
  - Retribution's band lookup, replaced by `side`;
  - `TalentEffect::band_gated`.
- The passives Retribution and Holy wrath check `leans` where they fire.

One behaviour changes. A paladin who is not good no longer sees Smite greyed and unanswered: it is
not listed, as the wrong side's rite is not listed today.

**Sanctuary's look** follows the sign too. `hallow()` picks dread or hallowed ground by the
faith's face today (`world/classes/sanctuary.rs:151`). It would be dread for −1 or less and
hallowed otherwise. The rule is the same either way.

**What moves a character off 0** is the deeds that move alignment today (`data/alignment.toml`
`[shift]`): a hostile evil kill +10, a debt paid +5, peace made +5, a prayer ±, a quest, a theft
−100, eating kin. The start is rarely 0, because race, birth animal and background story each move
it (`docs/dev/alignment.md` "State"); a human of no nudge starts at 0.

## 1. What a faithless priest or paladin can do

**Everything left in their level table** (the trim below), each sided power by the sign alone.
There is no "Smite of the Dark": a paladin who is not good holds no Smite.

**Consecrate and Defile** have two halves (`world/classes/rite.rs`):

- **The ground half** (lift an unholy room or level; curse the ground) is unchanged.
- **The altar half makes an altar faithless.**
  - Any altar on or beside the player that is not already old becomes an **old altar** (`Altar`
    of side Neutral with no faith, `AltarKindId::Old`, "unaligned" in the data, `altars.toml`
    `[unaligned]`). That covers a hallowed, unhallowed or crude one, and a home altar.
  - An old altar and a spent one have no work for the rite. A spent one made old would offer the
    gamble again, and loot sources deplete (the integrator, #2940).
  - Making an altar faithless serves no god, so these go: the standing gate, the strain, the
    wrath, the won-or-lost draw, and the priced rows. Concretely:
    - `rite_heard` and `rite_unheard`;
    - `Row`;
    - `[rite] standing`, `old`, `other` and `turn` in `prayer.toml`;
    - `Trigger::Rite`;
    - the `RiteQuestion` priced row.
  - On a town's level the town still turns (`world/people/town_outrage.rs`), and its question
    stays.
  - `altar_for` loses its faith and side parameters.
- **The nudge** reuses the deeds that exist:
  - `Deed::Consecrated` (`consecrate = 50`) and `Deed::Desecrated` (`desecrate = -50`) count on
    every use, ground or altar. The data sets the amount.
  - `LevelState::desecrated`, Defile's once-per-level limit (`defile_ground.rs:92`), goes.
  - `Deed::DedicatedHoly`, `Deed::DedicatedDark` and their `dedicated_good` and `dedicated_evil`
    shifts go, because no altar is dedicated any more.

## The trim

Keep what works faithless or is sided by sign. Remove what is faith-entangled or overlapping.

| Ability | Class | Verdict |
|---|---|---|
| Mend, Blessing, Cure wounds, Renewal, Silence, Rebuke, Benison | priest | keep: never read the faith |
| Sanctuary | priest | keep: its look follows the sign |
| Consecrate, Defile | priest, paladin | keep, sided by sign; the altar half makes altars faithless |
| **Communion** | priest | **remove**: it reads the faith (a dark faith's prayers at half price in unholy places). The priest's later prayer discount replaces it |
| Smite, its modes, Lay on hands, Retribution, Holy wrath | paladin | keep, `side = "good"` |
| Divine grace, Purity of body, Bulwark, Avatar | paladin | keep: plain passives |
| Blessing, Brand, Unbinding | paladin | keep: spells |
| **Holy radiance** | paladin | **remove**: a light toggle with its own code (`class_ability.rs:244`) that overlaps Brand's light, the scroll of light and Branding smite's mark |

**Removed:** 2 abilities with their code (slice 2).

## 2. Head start, and steering to faiths

**None.** The class `faith` field is removed: "holy" for the paladin, "any" for the priest
(`classes/README.toml`). With it go:

- `NeedsFace`;
- `ClassDef::closed_by_faith` and `close_classes` (`content/faith.rs:443`);
- the class parameter of `Content::faiths_open` (`:494`), so `convert::takes_in` no longer looks up
  the class.

The race alone decides which faiths a character may take up (`races.toml`). So a paladin may take
up the Dark, and the goblin and the lizardfolk may be priests. Entry requirements per faith are a
later design.

## 3. May a background start with a faith?

**No.** Everyone starts faithless (#2810), and a faith is taken up only by Pray at an altar.

## 4. Pointing them at an altar

**No change.** No class power waits for a faith.

- Pray is listed for everyone, greyed for the faithless.
- Beside an altar they may take up, it says "To pray here is to take up this god's faith."
- Cēaptūn (`levels/ceaptun.toml:82`) and Līctūn (`levels/lictun.toml:91`) have the Mynster's
  altars.

The elf, dwarf and gnome altar gap is still there: there is no fixed Elder Light or Spark altar,
and the Glimmering's is only at Gimmwīc, at depth 11. It is now a gap in prayer, not in a class,
and it is left to the gifts design.

## Later (named, not designed)

- **Gifts from a god**, open to all classes: the religion-specific powers, Communion and Holy
  radiance among them.
- **The class enhancers of the shared religion system** (#2791):
  - the priest's prayers cost less, so asking for interventions delays gifts less;
  - the paladin gains piety some percent faster.
- **Entry requirements per faith.**
- **A way to defy all gods.**

## Build slices

1. **Faith-free, by sign.**
   - Remove `faith_bound` and its check, and the two `smite.rs` faith checks.
   - Add `Actor::leans`. `held_for` reads it.
   - Replace the seven talents' `alignment = { min = "kind" }` with `side = "good"`, and add it to
     Holy wrath.
   - Remove the talent `alignment` field, `World::answered` and `unanswered` and their lines, and
     Retribution's band lookup.
   - Rewrite the tests that read bands or `faith_bound`: `convert_tests::the_faith_bound_gifts_wait_for_a_faith`,
     the "unanswered" cases, and `alignment_tests.rs`.

   Red tests:
   - `a_faithless_paladin_at_plus_1_smites`: listed, hits with its bonus, spends zeal.
   - `a_paladin_at_minus_1_does_not_smite`: not listed, so `use:smite` is refused.
   - `a_paladin_at_0_holds_no_holy_power`.
   - `holy_wrath_and_retribution_fall_only_for_the_good`.

   Wiki: `class-paladin.md`, `prayer.md`.
2. **The trim, code and all.**
   - Communion:
     - its talent;
     - `FaithEffect::Communion` and `FaithMods::communion`;
     - `World::communes`, and the prayer and worship in unholy places (`world/faith/dark_face.rs`,
       `pray.rs`, `worship.rs`);
     - the drain sparing (`world/fixtures/rooms.rs:96`).
   - Holy radiance:
     - its talent;
     - `FaithEffect::Radiance` and `ClassActive::HolyRadiance`;
     - its tests;
     - its place in `tests/action_fuzz.rs:105` and `docs/dev/cli.md`.
   - Both go from:
     - the en and fi language files;
     - the data comments (`talents/README.toml`, `prayer.toml`, `piety.toml`, `03-priest.toml`);
     - `docs/dev/prayer.md`, `piety.md` and `progression.md`;
     - the wiki (`prayer.md`, `piety.md`, `altars-forges-springs.md`, `TERMS.md`).

   Red test: `the_paladin_and_priest_tables_hold_no_removed_ability`. Run `cargo xtask wiki`.
3. **The rite and Sanctuary by sign, the altars made faithless.**
   - The altar half makes an altar old.
   - The gate, the strain, the wrath, the draw and the priced rows go, with their data and
     `Trigger::Rite`.
   - Every use is a `Consecrated` or `Desecrated` deed, so `LevelState::desecrated` and the
     dedicated deeds go.
   - Sanctuary's look follows the sign.

   Red tests:
   - `a_priest_at_0_holds_neither_rite`.
   - `a_priest_of_the_mynster_at_minus_1_holds_defile_not_consecrate`: the sign wins over the
     faith.
   - `consecrating_an_altar_makes_it_old`: a Mynster priest at Cēaptūn's home altar.
   - `consecrating_moves_alignment_toward_good`: at an altar; no deed on main.
   - `defiling_twice_on_a_level_moves_alignment_twice`.
   - `a_priest_of_the_mynster_at_minus_1_kneels_to_dread_ground`.

   Docs: `docs/dev/faith.md` "The rite", `docs/design/defile.md`'s altar rows, the module docs of
   `rite.rs` and `sanctuary.rs`, and `docs/dev/alignment.md`'s hooks. Wiki: `class-priest.md`,
   `altars-forges-springs.md`.
4. **No class in faith.**
   - Remove the class `faith` field, `NeedsFace`, `closed_by_faith`, `close_classes`, and
     `faiths_open`'s class parameter.
   - Rewrite `convert_tests::an_altar_of_a_faith_closed_to_them_refuses_free` as a race case.
   - Rewrite `character.rs`'s `a_class_its_peoples_faith_fails_is_closed_to_them` (lines
     1232–1260).
   - Update `heresy.rs`'s docs and `xtask/src/wiki/character.rs`.

   Red tests:
   - `a_human_paladin_takes_up_the_dark`;
   - `a_goblin_may_be_a_priest`.

   Docs: `classes/README.toml`, `docs/dev/faith.md`. Wiki: `character.md`.

Order: 1 first; 2, 3 and 4 in any order after it. No piety number changes (#2915).
