# The Priest and the Paladin: thinner, on shared systems (#2796, #2799)

Part of #2791. Written against `origin/main` at b1f5ddfa5; approved by the owner on 2026-12-06
with the changes to the gifts (§4, §5) and the rite (§7) folded in. Nothing here is built. It builds on:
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
- **The gifts' costs** (owner, 2026-12-06; §4), every number in data:
  - **Lay on hands** spends all the mana held, no stamina, and heals twice that; what overheals
    becomes a **shield**;
  - **Smite** spends 3 stamina and half the mana held, and its extra dice grow with that mana;
  - **Holy wrath** is a toggle: while on, it drains stamina and mana every turn, and every melee
    swing strikes all the hostiles beside the player.
- **The shield** is a new general concept (§5): temporary hit points, one per actor, that damage
  takes first. Only Lay on hands grants one for now.
- **Zeal is removed**, with everything that exists only for it: the pool, the sin rule, Zealot,
  Retribution, the three smite modes and Avatar. Follow-up, not designed here: a sword-capable
  martial-arts style could take zeal's flurry role.
- **Removed as well: Sanctuary.** No alignment requirement anywhere (#642): a sided power lies
  dormant at 0 or below.
- **The owner's enhancers:**
  - **Ordained** (priest): an answered prayer costs 75 % of its piety.
  - **Anointed** (paladin): every piety gain is +25 %, so the Mynster's gifts come sooner.
- **The rite becomes two spells** (owner, 2026-12-06; §7): Consecrate in Abjuration, Defile in
  Necromancy, learned like any spell.
- **Machinery:**
  - added: 2 talent effect kinds, a cap parameter on `please_god`, a faith's `gifts` field with
    its one hook, the shield (one actor field, one grant, one read in `hurt`), Holy wrath's
    status and its per-turn drain, and a `rite` spell effect;
  - removed: zeal and its 6 talents' code, Sanctuary, and the rite's two talents.

## 1. Decisions

| Question | Decision | Why |
|---|---|---|
| Is there a system to generalize? | **Religion**. Gifts are its missing piece; this design starts them with one faith | Owner, 2026-12-04, recorded in `faithless-priest-paladin.md:12-16`: *"we will move religion specific stuff into gifts from god open to all classes … classes as backgrounds much like DCSS"* |
| Smite | **A gift of the Mynster** (§3), not a class row | Owner, 2026-12-06: *"smite is something we want somehow keep in the game. it probably goes into some goodly religion."* |
| Which faith | **The Mynster** (`faiths/010-mynster.toml`) | "Mercy, burial, and the sick" (its description): Smite falls hardest on the unholy (`talents/smite.toml:8`, `unholy = 1`; `rules/smite.toml:7`), and Lay on hands mends. It is the humans' church, open to humans, half-elves, halflings and half-orcs (`races.toml:157,189,263,325`), the paladin's peoples, with altars at Cēaptūn, Līctūn and Fennmynster |
| Zeal | **Removed**, with what exists only for it | Owner, 2026-12-06: *"zeal is whatever and can go. it's basically a martial flurry. perhaps we later have a martial arts style that can work with swords or something"* |
| Branding, Wrathful, Banishing smite | **Removed** | Each is a zeal-priced active riding Smite's blow: three menu rows for one blow (`world/classes/smite.rs:39-200`, 29 sites). Owner: *"remove troublesome ones"*. Smite keeps its unholy die |
| Retribution, Avatar, Zealot | **Removed** | Retribution spends zeal by itself. Avatar only makes Lay on hands and Holy wrath stronger. Zealot only builds zeal (`talents/zealot.toml:7`) |
| Lay on hands, Holy wrath | **Gifts of the Mynster**, with Smite | Mercy and the dead: the faith's own |
| The gifts' costs | §4: Lay on hands all the mana; Smite stamina and half the mana; Holy wrath a toggle that drains both | Owner, 2026-12-06: *"lay on hands: no stamina cost. Consts entire mana pool. gives healing equal to 2x mana consumed. Overheal as temporary hitpoints shield … that last like 1 minute max (duration per source, not universal rule)."* *"smite: stamina and mana const -- perhaps 50% of current mana? extra damage depends on number of mana consumed."* *"Holy wrath should consume stamina and mana every turn it is active. Each swing during holy wrath targets ALL adjacent enemies."* |
| The shield | **A general concept** (§5), in its smallest form | The same words: *"new concept, should work like wow shields or dnd temp hitpoints"* |
| Sanctuary | **Removed** | It reaches creature movement, spawning, summoning, blinking, stair-following, the paces, the rest loop, the dumps and the look: about 40 sites in 28 files. Hallowed ground could be a later gift |
| The rite | **Two spells** (§7), not talents | Owner, 2026-12-06: *"make consecrate and defile spells instead. I don't like spells-likes being handed as talent picks"* |
| Alignment requirement | **None**: sided gifts and spells lie dormant off their side | #642, owner, 2026-10-28, as the issue records: *"just remove the stupid alignment requirements from paladin. The smite just does not work if they are not good or something. do not track fallen status or anything like that."* Exactly 0 holds neither (`world/turn/actor.rs:386-392`) |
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
- The spells are enhancers, because each has a grimoire (`grimoires.toml:1-12`). Consecrate
  and Defile are spell rows now (§7), as Mend's is.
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

## 4. The Mynster's gifts (owner, 2026-12-06)

Each number below is a **default in data** (the talent's effect), for balancing later.

| Gift | Data | Rule |
|---|---|---|
| Lay on hands | `lay_on_hands { heal_per_mana = 2, shield_seconds = 60 }`, no `resource` | Spends **all the mana held**, no stamina; refused (no time, said) at 0 mana. Heals `heal_per_mana` × the mana spent, by magic (`heal_by_magic`: bleeding stops). What would go above the maximum becomes a **shield** (§5) for `shield_seconds`. The time of a cast, as now |
| Smite | `smite { mana_percent = 50, per_mana = 4, sides = 4, aim = "presence", unholy = 1 }`, `resource = { id = "stamina", cost = 3 }` | Spends 3 stamina and `mana_percent` % of the mana held, rounded down. Its extra dice are 1 die of `sides` per `per_mana` mana spent (rounded down; the level no longer counts), plus the `unholy` die, kept. With too little mana it spends none and swings with no extra dice: a warrior of the Mynster still smites. Refused only without the stamina |
| Holy wrath | `holy_wrath { dice = "1d6", stamina = 1, mana = 2, status = "holy_wrath" }` | An **active toggle** (a `ClassActive`, a row in the abilities menu, `use:holy_wrath`), no longer a passive. Turned on: the player suffers the status (`status/holy_wrath.toml`, shown as Raging is), for a wait's time; refused (no time) with less than one turn's price held. Every base turn it lasts, in `World::live` (`world/health/status.rs:501`, where rage decays), it takes `stamina` and `mana`; when either cannot be paid, it ends. **Used again, it ends**, taking no time: a default, since nothing in the owner's words binds it as Rage is bound. While on, **every melee swing strikes every hostile beside the player** (below), and **the +`dice` against the unholy stays** (a default), on every blow, shot and throw that hits while it is on |

**All adjacent: no new machinery.** Whirl and Staff sweep already strike every hostile beside the
player, clockwise from the aimed direction, each with the end of an attack's free blows
(`World::sweep`, `world/combat/weapon_active.rs:431-484`, over `hostiles_beside`,
`world/classes/class_ability.rs:229`; Roundhouse walks the same list for kicks). Its strike loop
is split out of `sweep` (which keeps its refusal and `pay_active`) so that a melee attack in a
direction, while Holy wrath is on, takes that loop from the direction attacked, at `to_hit` 0, for
the price of one attack. A swing with nobody beside it is an ordinary attack.

## 5. The shield (a new general concept)

Temporary hit points, as a D&D or WoW shield: the smallest form.

| Part | Form |
|---|---|
| State | `Actor::shield: Option<Shield { hp: i32, until: GameTime }>` (`world/turn/actor.rs:124`), one per actor, **saved with the actor** (pinned saves: no shim) |
| Grant | `World::grant_shield(id, hp, until)`: the new shield replaces the one held **only if it is larger** (an expired one counts as none). Never added together. The new one brings its own `until` |
| Damage | In `World::hurt` (`world/combat/fight.rs:1301`), after the soak and Immune to pain, before anything else (Unstoppable, the tally, the hit points): the shield takes what it can, and only the rest goes on. A blow it takes whole costs no hit points |
| Expiry | Read lazily: a shield whose `until` has passed is none (`Actor::shield_at(now)`). Nothing ticks, nothing is said |
| Duration | **Per source**, never a rule of its own: each grant names its seconds in its own data (Lay on hands' `shield_seconds`) |
| Shown | The status bar beside the hit points and the character sheet, from the perception snapshot (the player's own) |
| Later | Other spells and items may grant one through `grant_shield`; this design builds only Lay on hands' use |

## 6. Ordained and Anointed (neither exists yet)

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

## 7. The rite as spells

Consecrate and Defile stop being talents (`talents/consecrate.toml`, `talents/defile.toml` go,
and with them `ClassActive::Consecrate`/`Defile` and the `consecrate`/`defile` talent effects).
They become spells, learned like any spell: from a class row, a scroll, or its grimoire (a study).

| Spell | Data (defaults for balancing) |
|---|---|
| Consecrate (`spells/consecrate.toml`) | `school = "abjuration"`, `difficulty = 18`, `mana = 15`, `casts = 10`, `kind = "utility"`, `shape = "self"`, `effect = { rite = "consecrate" }` |
| Defile (`spells/defile.toml`) | `school = "necromancy"`, the same numbers, `effect = { rite = "defile" }` |

- **Why these numbers.** 18 is the difficulty of Renewal, the priest's other level-9 spell. The
  mana (given outright, as Identify's) and the minute's work (10 casts) are the rite's own today
  (`talents/consecrate.toml`: `mana = 15, time = "1m"`).
- **Why these schools.** Lifting a curse is warding (`skills/abjuration.toml:4`), and cursing
  ground is necromancy. Restoration is not used (#3018).
- **One spell effect, `rite`**, whose cast calls the rite as it is (`world/classes/rite.rs`): the
  ground half, the altar half and the deed are unchanged. Its refusals (nothing to lift, the
  town's question) come before the mana. Its side stays: a caster leaning the other way, or at
  exactly 0, is refused, free (the dormant rule).
- **The tables keep their rows** as spell rows (priest 9: both; paladin 12: Consecrate), as
  Mend's row is.
- **Each gets a scroll** (`objects/scroll_of_consecrate.toml`, `scroll_of_defile.toml`), so a
  grimoire, and anyone may learn it.
- **Dropped:** the shared menu arm and the `class_holders` line, which existed only for the pick.

## 8. Slices (test-first; one behaviour per test)

| Slice | Change | Red first |
|---|---|---|
| S1 | Gifts: the field and the hook (§3); Smite, Lay on hands and Holy wrath leave the paladin table | `rising_to_blessed_with_the_mynster_gives_smite`; `piety_dev_gives_the_gifts_below_it`; `a_gift_is_kept_when_piety_falls` |
| S2 | Zeal removed: the pool (`resources.toml:110-126`), `grants_resource` on Smite, `sin_empties` (`rules/smite.toml:8-10`, `content/smite.rs:16-17,31,44-53`, `world/character/alignment.rs:110-125`); Smite pays 3 stamina; Lay on hands pays all the mana held and heals by it (§4; the overheal is lost until S7); the Oath unique (`uniques/oath.toml:16-17`) on stamina | `a_smite_spends_stamina`; `lay_on_hands_spends_all_the_mana_held`; `lay_on_hands_heals_more_for_more_mana`; `lay_on_hands_is_refused_without_mana`; loader `a_zeal_resource_is_unknown` |
| S3 | Removed: the three smite modes (`smite_mode`, `SmiteMode`, their `ClassActive`s), Retribution, Avatar, Zealot | loader `a_smite_mode_effect_is_unknown`, `a_retribution_effect_is_unknown`, `an_avatar_effect_is_unknown` |
| S4 | Sanctuary removed. The full site list is in this file at 1f90b8ffd §2.5. The sanctuary **room** stays | loader `a_sanctuary_effect_is_unknown` |
| S5 | Ordained and Anointed (§6) | `ordained_takes_its_percent_off_the_price`; `anointed_raises_a_gain_by_its_percent_rounded_down`; `anointed_leaves_a_loss_whole`; `anointed_worship_stops_at_the_cap` |
| S6 | The rite as spells (§7): the two spells, their scrolls, the `rite` effect; the talents, their `ClassActive`s and effects removed | `casting_consecrate_lifts_a_curse`; `a_wizard_who_learns_defile_can_cast_it`; `the_rite_spell_is_refused_off_its_side_with_no_mana_spent`; loader `a_consecrate_talent_effect_is_unknown` |
| S7, after S2 | The shield (§5): the field, `grant_shield`, the read in `hurt`, the status bar and the sheet; Lay on hands' overheal becomes one | `a_shield_takes_damage_before_hit_points`; `a_smaller_shield_does_not_replace_a_larger`; `a_shield_is_gone_after_its_time`; `a_shield_is_kept_in_the_save`; `lay_on_hands_overheal_becomes_a_shield`; a screen snapshot of the status bar with one |
| S8, after S2 and S3 | Smite's mana (§4): half the mana held, its dice by the mana spent | `a_smite_spends_part_of_the_mana_held`; `more_mana_spent_gives_more_smite_dice`; `a_smite_with_no_mana_still_lands` |
| S9, after S3 | Holy wrath a toggle (§4), on the sweep's shared loop | `using_holy_wrath_again_ends_it`; `holy_wrath_drains_stamina_and_mana_each_turn`; `holy_wrath_ends_when_mana_runs_out`; `a_swing_in_holy_wrath_strikes_every_hostile_beside` |

**Tests that go with their code:**
- `smite_mode_tests.rs` and `world/creatures/retribution_tests.rs`;
- the zeal, Avatar and Retribution cases in `smite_wrath_tests.rs`, `resource_tests.rs` and
  `alignment_tests.rs`;
- `world/classes/sanctuary_tests.rs`, and the hallowed cases in `ui/look.rs:1036-1042`,
  `light_tests.rs`, `stair_followers_tests.rs` and `caster_tests.rs:174`.

Read each before deleting: some are the room's.

**Snapshots** (regenerate and read): `abilities-menu-class` (S1, S3, S6, S9), `abilities-menu-spells`,
`abilities-priest-60`, `abilities-priest-dark-60` (S4, S6), and the `talents-screen*` and
`level-up-*` offers. No golden.

**Homes to update:**
- Spec:
  - `spec/12-character.md:53-54`: the sin rule goes, and a sided power lies dormant;
  - `:175-179`: gifts, the priest's lower price;
  - `spec/10-combat.md:46` (Retribution), `spec/11-magic.md:64` (Zeal), `spec/07-generation.md:116`.
- Docs:
  - `docs/dev/faith.md` (gifts), `combat.md` (the shield in `hurt`), `spells.md` (the rite), `piety.md`, `prayer.md:7-9,265`, `resources.md:177-188`;
  - `alignment.md:63-73,111`, `combat.md:174-175`, `progression.md:63,188`,
    `special-rooms.md:658-700`;
  - `docs/design/paladin-smites.md` gets a header line: superseded by this.
- Wiki:
  - `class-paladin.md`, `class-priest.md`, `zeal.md` (deleted), `piety.md` (gifts, Anointed),
    `prayer.md:178`;
  - `stances.md:56`, `abilities.md:73-74`, `cursed-and-hallowed.md:89-100`, `TERMS.md:262`;
  - `hit-points.md` (the shield), `mana.md` (the gifts' mana);
  - the generated tables (`cargo xtask wiki --check-links`).
- Language, en and fi:
  - new: the two talents, the gift line (it reuses the class's `GAIN_TALENT` wording), the two
    rite spells, the shield's status-bar and sheet labels, Holy wrath's status and its end, and
    the refusals (Lay on hands without mana, Holy wrath unpaid);
  - removed: the modes', Retribution's, Avatar's, Zealot's and Sanctuary's lines, zeal's
    resource lines, and the rite talents' lines;
  - check with `cargo xtask lang --check --strict fi`.

Saves are pinned per version, so there is no shim. Every slice changes the content fingerprint.
