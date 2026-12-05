# The Priest and the Paladin: thinner, on shared systems (#2796, #2799)

Part of #2791. Written against `origin/main` at b1f5ddfa5. Nothing here is built. It builds on:
- the faithless design (`faithless-priest-paladin.md`, built);
- martial arts (`martial-arts.md`): stamina is universal and Ki is gone;
- the warrior (`class-warrior.md`): parked talents;
- the 3.5 schools (#3018): Restoration is gone.

No questions are open: each is decided by the owner's words or by a merged precedent. Paths are
under `assets/data/` and `crates/ascmearc-core/src/` unless given in full.

## Summary

- **The common system here is religion**: prayer, piety, worship and offerings, which are already
  everyone's, and now the **first gods' gifts**.
- **Smite becomes a gift of the Mynster**, the humans' goodly church, open to every class. It
  comes with Lay on hands and Holy wrath, at piety bands. The smallest gift form is 1 faith field
  and 1 hook (§3).
- **Zeal is removed**, with everything that exists only for it: the pool, the sin rule, Zealot,
  Retribution, the three smite modes and Avatar. Smite and Lay on hands cost stamina, the pool
  everyone holds. Follow-up, not designed here: a sword-capable martial-arts style could take
  zeal's flurry role.
- **Removed as well: Sanctuary.** No alignment requirement anywhere (#642): a sided power lies
  dormant at 0 or below.
- **The owner's enhancers:**
  - **Ordained** (priest): an answered prayer costs 75 % of its piety.
  - **Anointed** (paladin): every piety gain is +25 %, so the Mynster's gifts come sooner.
- **The rite (Consecrate, Defile) is a pick** for anyone trained in Abjuration or Necromancy.
- **Machinery:**
  - added: 2 effect kinds, a cap parameter on `please_god`, a faith's `gifts` field with its one
    hook, and the siblings' shared menu arm and `class_holders` line;
  - removed: zeal and its 6 talents' code, and Sanctuary.

## 1. Decisions

| Question | Decision | Why |
|---|---|---|
| Is there a system to generalize? | **Religion**. Gifts are its missing piece; this design starts them with one faith | Owner, 2026-12-04, recorded in `faithless-priest-paladin.md:12-16`: *"we will move religion specific stuff into gifts from god open to all classes … classes as backgrounds much like DCSS"* |
| Smite | **A gift of the Mynster** (§3), not a class row | Owner, 2026-12-06: *"smite is something we want somehow keep in the game. it probably goes into some goodly religion."* |
| Which faith | **The Mynster** (`faiths/010-mynster.toml`) | "Mercy, burial, and the sick" (its description): Smite falls hardest on the unholy (`talents/smite.toml:8`, `unholy = 1`; `rules/smite.toml:7`), and Lay on hands mends. It is the humans' church, open to humans, half-elves, halflings and half-orcs (`races.toml:157,189,263,325`), the paladin's peoples, with altars at Cēaptūn, Līctūn and Fennmynster |
| Zeal | **Removed**, with what exists only for it | Owner, 2026-12-06: *"zeal is whatever and can go. it's basically a martial flurry. perhaps we later have a martial arts style that can work with swords or something"* |
| Branding, Wrathful, Banishing smite | **Removed** | Each is a zeal-priced active riding Smite's blow: three menu rows for one blow (`world/classes/smite.rs:39-200`, 29 sites). Owner: *"remove troublesome ones"*. Smite keeps its unholy die |
| Retribution, Avatar, Zealot | **Removed** | Retribution spends zeal by itself. Avatar only makes Lay on hands and Holy wrath stronger. Zealot only builds zeal (`talents/zealot.toml:7`) |
| Lay on hands, Holy wrath | **Gifts of the Mynster**, with Smite | Mercy and the dead: the faith's own. Lay on hands costs stamina (6) |
| Sanctuary | **Removed** | It reaches creature movement, spawning, summoning, blinking, stair-following, the paces, the rest loop, the dumps and the look: about 40 sites in 28 files. Hallowed ground could be a later gift |
| Alignment requirement | **None**: sided gifts and picks lie dormant off their side | #642, owner, 2026-10-28, as the issue records: *"just remove the stupid alignment requirements from paladin. The smite just does not work if they are not good or something. do not track fallen status or anything like that."* Exactly 0 holds neither (`world/turn/actor.rs:386-392`) |
| Enhancers | Ordained 75 %, Anointed +25 %, in data | Owner, 2026-12-04 (recorded as above): *"Priest gets discount on prayers (ie, delay gifts less by asking interventions) and paladins might have accelerated piety gain by some %"* |

## 2. What each class keeps

| Level | Priest (`classes/03-priest.toml:36-47`) | Paladin (`classes/06-paladin.toml:30-46`) |
|---|---|---|
| 1 | Mend, **Ordained** (new) | **Anointed** (new) |
| 3 | Blessing, Cure wounds | |
| 6 | | Divine grace, Blessing |
| 9 | Consecrate, Defile, Renewal | |
| 12 | Silence | Consecrate |
| 14-24 | Rebuke (18), Benison (24) | Brand (14), Purity of body (18), Unbinding (20) |
| 50 | | Bulwark |
| Gone | Sanctuary (50) | to the Mynster: Smite, Lay on hands, Holy wrath; removed: Branding, Wrathful and Banishing smite, Retribution, Avatar |

What is left:
- **The priest**: a caster of the healing and warding spells, with the rite and cheaper prayers.
- **The paladin**: a fighter with the light spells, good health, and faster piety. A human
  paladin of the Mynster earns Smite sooner than anyone.
- The spells are enhancers, because each has a grimoire (`grimoires.toml:1-12`).
- Divine grace, Purity of body and Bulwark use effect kinds others share.

## 3. The gift (smallest form)

| Part | Form |
|---|---|
| Data | `faiths/010-mynster.toml`: `gifts = [{ standing = "favoured", talent = "lay_on_hands" }, { standing = "blessed", talent = "smite" }, { standing = "exalted", talent = "holy_wrath" }]` (bands `piety.toml:65-117`: 250, 750, 1750) |
| Hook | `World::set_piety` (`world/faith/piety.rs:145-171`), the one place a band is crossed for the player's own faith: on rising into a band, each of its gifts not held is taken and handed out (`class::hand_out`, as a pick). `set_piety_dev` (`:193`) goes through it too, so `piety:N` gives the gifts in a replay |
| Talents | The three stay `granted`, sided (`side = "good"`) and in the class tree, named by no table: the warrior's parked form (`class-warrior.md` §5) |
| Losing piety | A gift is kept. Nothing given is ever taken (`spec/12-character.md:171`) |
| Wiki | A generated row per gift on the faith's page |

That is 1 field, its loader check (the talent exists and is `granted`) and 1 hook. A full gifts
design (other gods, gifts that wane) is the owner's "later" (*"lets put a lid on the god gifts"*,
`piety.md:73`) and gets its own clean-slate issue. This design only builds the form it needs.

## 4. Ordained and Anointed (neither exists yet)

| Talent | Effect | The one read |
|---|---|---|
| Ordained (`talents/ordained.toml`, priest 1) | `prayer_price { percent = 75 }` | `prayer_price` (`world/faith/pray.rs:345-348`): whole × place % × 75 %, rounded up as now |
| Anointed (`talents/anointed.toml`, paladin 1) | `piety_gain { percent = 25 }` | `please_god` (`piety.rs:124-141`): a gain above 0 grows by 25 %, rounded down. That covers deeds, kills, worship (`worship.rs:84`) and offerings (`sacrifice.rs:165`). Losses stay whole |

- **Worship's cap.** Worship takes `min(piety, cap − score)` before it calls `please_god`
  (`worship.rs:82-84`). `please_god` therefore takes the cap as a parameter and applies it after
  the bonus. The other callers pass none.
- **Real rates.** Deed worths are 1 to 10 (`piety.toml:131-137`). Rounding down, a deed below 4
  gains nothing. Consecrate gains 2, worship 2, and an offering worth 100 gains 25. The wiki
  states this exactly.
- **The strain is unchanged**, so a priest is not heard more often, only cheaper.

## 5. The rite as a pick

Consecrate and Defile drop `granted` and go to the `spellcraft` tree. Their `needs` are
`either = { skills = { abjuration = 20, necromancy = 20 } }, level = 9`:
- **Why these schools.** Lifting a curse is warding (`skills/abjuration.toml:4`), and cursing
  ground is necromancy. Both are trained-only (`docs/dev/skills.md:390`). The priest, paladin,
  wizard and witch train them (`classes/*.toml`). Restoration is not used (#3018).
- **The tables keep their rows.** A grant ignores needs (`world/classes/class.rs:64-84`), and an
  early pick gives a pick back (`:86-108`).
- **`side` stays.** The shared menu arm (`ability.rs:944-945`) takes `Consecrate | Defile` to
  Talent, and `class_holders` (`xtask/src/wiki/abilities.rs:344-348`) says "anyone who takes
  it". Whichever sibling slice lands first adds both.

## 6. Slices (test-first; one behaviour per test)

| Slice | Change | Red first |
|---|---|---|
| S1 | Gifts: the field and the hook (§3); Smite, Lay on hands and Holy wrath leave the paladin table | `rising_to_blessed_with_the_mynster_gives_smite`; `piety_dev_gives_the_gifts_below_it`; `a_gift_is_kept_when_piety_falls` |
| S2, after universal stamina (`martial-arts.md` N0) | Zeal removed: the pool (`resources.toml:110-126`), `grants_resource` on Smite, `sin_empties` (`rules/smite.toml:8-10`, `content/smite.rs:16-17,31,44-53`, `world/character/alignment.rs:110-125`); Smite 3 and Lay on hands 6 in stamina; the Oath unique (`uniques/oath.toml:16-17`) on stamina | `a_smite_spends_stamina`; loader `a_zeal_resource_is_unknown` |
| S3 | Removed: the three smite modes (`smite_mode`, `SmiteMode`, their `ClassActive`s), Retribution, Avatar, Zealot | loader `a_smite_mode_effect_is_unknown`, `a_retribution_effect_is_unknown`, `an_avatar_effect_is_unknown` |
| S4 | Sanctuary removed. The full site list is in this file at 1f90b8ffd §2.5. The sanctuary **room** stays | loader `a_sanctuary_effect_is_unknown` |
| S5 | Ordained and Anointed (§4) | `ordained_takes_its_percent_off_the_price`; `anointed_raises_a_gain_by_its_percent_rounded_down`; `anointed_leaves_a_loss_whole`; `anointed_worship_stops_at_the_cap` |
| S6 | The rite as a pick (§5), with the arm and the line | `a_wizard_with_abjuration_20_is_offered_consecrate_at_9`; `a_witch_with_necromancy_20_is_offered_defile_at_9` |

**Tests that go with their code:**
- `smite_mode_tests.rs` and `world/creatures/retribution_tests.rs`;
- the zeal, Avatar and Retribution cases in `smite_wrath_tests.rs`, `resource_tests.rs` and
  `alignment_tests.rs`;
- `world/classes/sanctuary_tests.rs`, and the hallowed cases in `ui/look.rs:1036-1042`,
  `light_tests.rs`, `stair_followers_tests.rs` and `caster_tests.rs:174`.

Read each before deleting: some are the room's.

**Snapshots** (regenerate and read): `abilities-menu-class` (S1, S3, S6), `abilities-menu-spells`,
`abilities-priest-60`, `abilities-priest-dark-60` (S4, S6), and the `talents-screen*` and
`level-up-*` offers. No golden.

**Homes to update:**
- Spec:
  - `spec/12-character.md:53-54`: the sin rule goes, and a sided power lies dormant;
  - `:175-179`: gifts, the priest's lower price;
  - `spec/10-combat.md:46` (Retribution), `spec/11-magic.md:64` (Zeal), `spec/07-generation.md:116`.
- Docs:
  - `docs/dev/faith.md` (gifts), `piety.md`, `prayer.md:7-9,265`, `resources.md:177-188`;
  - `alignment.md:63-73,111`, `combat.md:174-175`, `progression.md:63,188`,
    `special-rooms.md:658-700`;
  - `docs/design/paladin-smites.md` gets a header line: superseded by this.
- Wiki:
  - `class-paladin.md`, `class-priest.md`, `zeal.md` (deleted), `piety.md` (gifts, Anointed),
    `prayer.md:178`;
  - `stances.md:56`, `abilities.md:73-74`, `cursed-and-hallowed.md:89-100`, `TERMS.md:262`;
  - the generated tables (`cargo xtask wiki --check-links`).
- Language, en and fi:
  - new: the two talents, and the gift line, which reuses the class's `GAIN_TALENT` wording;
  - removed: the modes', Retribution's, Avatar's, Zealot's and Sanctuary's lines, and zeal's
    resource lines;
  - check with `cargo xtask lang --check --strict fi`.

Saves are pinned per version, so there is no shim. Every slice changes the content fingerprint.
