# Polymorph: species and layers

Design for #3022 (draft; merging approves it). Written against `origin/main` at 42000667c.
Every number lives in data. The game keeps them hidden, and the wiki states them exactly.

## Summary

The owner asked for two things: a druid who turns into a bear for a while, and lasting changes,
from another race to a rat. They then made the general system the foundation: a species with
layers that can be changed ad hoc, where profane gifts are layers that carry over to a new body
("a 3 armed dwarf polymorphing into a goblin would still have 3 arms").

- **Effective body = body type + race (if any) + layers, in order.** The layers are racial
  talents, birth-sign gifts, boons, profane gifts, and new **templates**. All of them are talents
  on `Actor::boons` (actor.rs:294), and `stars::grant` (stars.rs:25) reapplies them.
- **A form swaps the body type.** `Actor::creature` (actor.rs:132) becomes the form's type, so 175
  readers of the body follow it with no change of their own. One new `Actor` field,
  `underneath`, keeps the true type and the stashed gear, for any actor.
- **Three readers change** so a shaped actor keeps who it is:
  - `faction()` and `nature()`. Today they follow the type, so a bear would join `wildlife`.
  - `race_of`, which today filters on `ActorKind` alone.
  - `ate_corpse`.

  The rule behind them: a player is known by `ActorKind`, never by the creature id. §2 lists every
  reader.
- **The body is recomputed from the active forms** whenever one begins or ends. A bear shape that
  ends under a rat curse leaves a rat.
- **Gear:** as a beast form begins, everything carried is stashed in `underneath`. It comes back
  as the form ends. Nothing is lost and nothing falls.
- **Short-term:** *Bear shape* (Transmutation) gives a timed status with `form = "bear"`. Its HP
  scales with the caster's level. Death in it is death.
- **Permanent:** `World::change_race` changes the race. A **rat curse** is a template layer with
  `form = "rat"` and a `kin_to vermin` effect. The rat can still talk, carry, and open doors, so
  the win is never softlocked. How permanent it is goes to the owner (Q6).
- **New things, counted:**
  - `Actor::underneath`
  - the status field `form`
  - the `template` tree and `templates/` (fields `needs`, `form`, `alignment`, `cured_by`)
  - an optional `tags` on races
  - an optional `needs` on gift effects
  - `rules/polymorph.toml`
  - `World::change_race`, `World::reshape`, and an actor-generic `World::bestow(actor, id)`
  - one ability, *Resume your shape*
  - content: one spell, one status, one template, a trap, and a potion

## 1. The body

| Part | Comes from | Reader |
|---|---|---|
| Glyph, speed, natural attacks and their dice, hide, ears, nose, footsteps, weight, swims, opens_doors, innate regen, immunities, blood, type tags | the **body type** | follows `actor.creature` already (§2, B) |
| Size, carry, resistances, light-blindness, rotten food, disease checks | the race; in a form, the form's type | `race_of` (mod.rs:520): **changed** to answer `None` while `underneath` is set. A bear-shaped half-orc loses `eats_rotten` and a bear-shaped dwarf the dwarf's resistances, which is intended (the wiki says so) |
| Eyes | the race's profile, or the form's | `base_vision` (eyes.rs:32), **changed**. Layers still better them (eyes.rs:52) |
| Strength, Dexterity, Toughness | your scores; **in a form, the form's scores plus your layers' `stat` effects** | only `stats_with` (actor.rs:529), **changed**. `raised_stats` (actor.rs:521) stays yours, and level-up HP reads it (experience.rs:277), so a level gained in a form adds your own Toughness modifier, not the bear's |
| Mind scores, skills, level, XP, spells, alignment, faith, hunger, level-up HP and mana, skill rolls, passive search, the craving | **always yours or your race's** | experience.rs:270, mana.rs:154, skill_roll.rs:76/148, search.rs:84, hunger.rs:35, craving.rs:66: unchanged |
| Faction, alignment side | **the true type** (`underneath`, else `creature`) | actor.rs:369/376: **changed** |

**HP in a form.** Maximum = the form's Toughness + your `hp_base` + the form type's `base_hp` ×
min(1, your level ÷ the form's `level`) × `form_hp_percent` (rules/polymorph.toml, 100). A
level-3 caster turned bear (level 12) gets a quarter of its 42. Current HP keeps its fraction of
the maximum at each change. A form is a bigger pool of HP, not a second life (Q2).

**`World::reshape(actor)`** runs at every start and end of a form, from `afflict` and `World::ended`
(buff.rs:185) and from a layer given or taken. The new body type is:
1. the last form status in `effects` (`Effects::add` keeps their order, status.rs:171); else
2. the last form layer on `boons`; else
3. the true type.

`reshape` sets or clears `underneath`, stashes or restores the gear, rescales HP, reruns
`shed_unworn` only on the way back, and drops the cached talent sum (its key now includes the
body, talent.rs:244).

## 2. Every reader of the type (the sweep)

I grepped every `content.creature(x.creature)`, every other content call on `x.creature`, every
`has_tag(x.creature)`, and every `"player"` and `ids().player` check outside tests.

| Class | Decision | Sites |
|---|---|---|
| **A. A creature's own action or a creature target** (never the player) | none | ai.rs:343/399/549/658, creature_cast.rs (6), aura.rs (4), gaze.rs, breath.rs, blink.rs, summon.rs (3), snatch.rs (3), spin.rs, split.rs, creature_burst.rs, hurl.rs, knock_away.rs, lurk.rs, unseen.rs:180/264, rooted.rs, surprise.rs:96 and notice.rs:317 (gated on `ActorKind::Creature`), rod.rs:244 (the area leaves out the player, rod.rs:234), actors.rs:148 (disguises are `hides` creatures), fight.rs:1535/1580 (`creature_dies`, the only `leave_corpse`), devour.rs:38, crystal.rs:193, curse.rs:126, material_drops.rs:20, loot.rs:112/148/154, malison.rs:39, sacrifice.rs:188, sign_picks.rs:124, pilfer.rs:88, dummy.rs:34, stair_followers.rs:62/72, pit.rs:128, endless.rs:137, tame.rs, charm.rs, companion.rs (7), ally.rs (3), beast_friend.rs:24/52, the allies' names (heal.rs:138, kept.rs, character_screen.rs:256), alignment.rs:77 (shopkeepers) |
| **B. The body: follows the form** | intended | actor.rs:476 (speed), 737/750 (hide), 986 (resistances when race is None), 1115 (ears), 1542/1553 (attacks), 1773 (a type's throw), 1851 (weight); fight.rs:373 (blow words); attacks.rs:189 (character sheet); schedule.rs:102/128/130/194/333 (action costs, swims); swim.rs:100; noise.rs:468/517/657; status.rs:110/378/414; fear.rs:94; disease.rs:62; dark_face.rs:42; bleed.rs:94; corrode.rs:105; unseen.rs:72/86/122; ambush.rs:122/151/158; light/cache.rs:294; web.rs:161/162/164; zone.rs:485; spell_rule.rs:65/73/362/363; heal_harm.rs:47; shrive.rs:38; smite.rs:156/203/236/266; burden.rs:230; mod.rs:546; actor.rs:1026; the glyph and look: glyphs.rs:73, seen.rs:169/175/181, below.rs:57/63, effects.rs:309, creature_particles.rs:206, truth.rs:93 (dump), dev.rs:132 |
| **C. Must stay the true type** | **changed in slice 1** | `faction` actor.rs:371, `nature` actor.rs:379 (`underneath`, else `creature`, so a creature works too); `ate_corpse` alignment.rs:189 (`player().creature` becomes `ids().player`); `race_of` mod.rs:520 |
| **D. The player by `ActorKind` or by id** | safe | phrase.rs:24 ("you" before the type), `level_of` fight.rs:1236, `holder_level` resource.rs:89, the death record (statue.rs:42, by race), every `"player"` id check (load_creatures.rs, quest.rs, shop.rs:507, ...: load time), `ids().player` in outcome.rs:553, hoard.rs:105, encounter.rs:648, den.rs:165, truth.rs:1656 (stance as seen: matches the C fix) |
| **E. Look mode on the player's own cell** | to check | look.rs:528/575/593 name a seen actor by type. Slice 1 adds the test `look_at_self_in_bear_shape_says_you` |

A comment on `Actor::underneath` states the rule for reviewers: "player-ness is `ActorKind`;
the type is the body."

## 3. Layers

| Today | Held as | Under this design |
|---|---|---|
| Racial talents | races.toml `talents`, racial.rs:24 | the race's layers. A change of race swaps them |
| Birth-sign gifts, altar boons | `Character::grants`, `boons` | layers, unchanged |
| **Profane gifts** | `profane` talents on `boons` (profane.rs:145) | layers. They carry over to any body |
| Ratfolk craving rows | `World::bestow` (fixtures/boons.rs:176) | layers |
| Beornhama's Wakes | an item's power (health/wakes.rs) | not a layer |
| Undeath, lycanthropy, vampirism | none exist | templates (§4) |

**Effects declare what they need.** A gift effect may carry `needs = "slots"`. The default is
`slots` for `bars_slot` and `opens_slot`, and nothing for every other effect. An effect is dormant
while the body cannot meet its need: a beast form has no slots. Nothing leaves `boons`, and the
effect works again in a body that fits.

| Gift | In another race | In a beast form |
|---|---|---|
| Three-armed (`opens_slot third_hand`, Presence −2) | kept: the third hand holds what it held | slot dormant (its weapon is stashed and comes back); Presence −2 counts |
| Prehensile-tailed (tail, Willpower −1); Many-fingered (ring, Dexterity −1) | kept | slot dormant; the score counts |
| Horned, Hoofed, Clawed, Wing-shouldered (`bars_slot`) | kept | the bar is moot; horns' hide, hooves' `kick_die`, and wings' speed count |
| Clawed (`unarmed_die 8`, bleeding on hit) | kept | the die is moot (the form's natural attack takes over, actor.rs:1542); the bleed rides the bear's claws |
| **Venom-toothed** (`unarmed_on_hit poisoned`, poison resistance) | kept | **kept: the bear's bite poisons** |
| Scaled, Thick-skulled, Glass-boned (`natural`) | kept | added to the form's hide |
| Deep-eyed and its kin (`vision`); Tailed (`swimmer`) | kept | kept |

## 4. Templates, for any actor

A template is a talent of a new `template` tree on `boons`, loaded like a gift (`effects`,
`excludes`, `replaces`, `undone`, `line`), with four more fields:

| Field | Does |
|---|---|
| `needs` | body tags it fits (`breathing`). The body's tags are the type's, plus the race's new optional `tags` (races.toml: `dwarf = ["dwarf", "breathing"]`), plus the layers'. A template that does not fit is refused ("Nothing takes hold."); one that stops fitting is dormant |
| `form` | a body type: the layer is a lasting form (the rat curse) |
| `alignment` | a one-time pull, `World::shift_alignment` (alignment.rs:90) |
| `cured_by` | the cures that take it off, by the status keys (`prayer` the temple's service, people/service.rs:59; a prayer use) |

- **Giving and taking:** `World::bestow(actor, id)` and `rescind(actor, id)` become
  actor-generic. For the player they rerun `stars::grant`, as now. For a creature they push onto
  its own `boons` and `talents`. So a creature's touch, a curse, a god, an item, or a meal can give
  a template to anyone. Slice 6 has a test that puts one on a kobold.
- **Tags a template adds** (undead, losing `breathing`) need `Actor::has_tag` across the 25
  `has_tag` callers (tag.rs:36). The first template that adds tags takes that change.
- **Combinations that come free:**
  - a vampiric rat
  - a bear-shaped dwarf with Deep-eyed's darkvision
  - a three-armed goblin
  - a scaled, venom-toothed bear
  - a Twice-born druid
  - a fiendish halfling, still small
- **What keeps them sane:** `needs`, the gifts' symmetric `excludes` and `replaces`, the dormancy
  rule, and one form at a time (the last one wins, §1).

## 5. Gear and actions

**The stash.** As a beast form begins, `World::reshape` moves every carried stack (worn, wielded,
and the pack) into `underneath.stash`, with the slot each was in. As the form ends, it puts them
back and re-equips them. Then `shed_unworn` (body_slots.rs:71) runs against the true body, so a
gift given or taken in the form settles once, on the way back. While stashed, no reader sees the
gear, so no `Mods::worn` change is needed: the bear swings no sword. A sapient form (a template
that keeps hands) stashes nothing.

| Action (actions.toml) | Bear shape | Rat curse |
|---|---|---|
| step, wait, hold_back, stairs, melee, kick, search, pray, eat (from the floor), climb | yes | yes |
| dig, forage, intimidate (a roar) | yes | no |
| open_door, close_door, pick_up, drop, chat (shops and services), drink | no (nothing carried; no hands) | **yes**: a cursed mind in a rat's body keeps its pack, its voice, and the cure's way |
| cast, read, study, scribe, decipher, wield, wear, body_armor, ready, reload, shoot, throw, light, hood, open_chest, unlock, pick_lock, craft, temper, whittle, salvage, gather, disarm, heal, song, steal, tame, throw_voice, call_familiar | no | no |

These are each form's `blocks`, refused through `World::refuse_blocked` (buff.rs:39). Q8 confirms
the table.

## 6. Bear shape (short-term)

- **Spell** `bear_shape`, *Bear shape*. Transmutation, buff, self, auto, verbal and somatic.
  Effect `{ status = "bear_shaped" }`. It grows like Haste (spells/haste.toml). Its difficulty is
  in data.
- **Status** `bear_shaped`: `form = "bear"`, `max = 6`, `eases = 60`, and the §5 blocks.
- **It ends** when it eases away, at will through *Resume your shape* (registered in
  `ascmearc_core::ability`, offered while a form that eases lasts, a turn's time), or by death.
- **Death in it is death** (Q2). The HP above is the pool.
- **Who gets it:** Q7.

## 7. Permanent changes

| | Another race | The rat curse |
|---|---|---|
| How | `World::change_race`: a potion of polymorph (a random other race), a polymorph trap | the template `rat_cursed`: `form = "rat"`, `kin_to vermin` (talents/README.toml:171, read by `beast_friend::calms`, so rats leave you be until you bite one: no new field), `cured_by` per Q6. Given by a trap, a curse, a creature's touch |
| Body | the race rewritten (character.rs:144) and `WorldState::vision` set to its eyes | the form (§1); the race stays underneath |
| Layers | the old race's go and the new race's come; gifts stay | all stay, with dormancy |
| HP, mana | `hp_base` moved by the races' difference: `hp`, plus `hp ÷ 2` per level gained up to `hp_level` (experience.rs:270). `mana_base` the same way (mana.rs:154) | §1 |
| Scores | yours (Q4 A) | §1 |
| Undone | by another change of race | Q6 |
| Sheet, graveyard | the new race | the race, with the curse among the layers |

## 8. Perception, saves, monsters

- **Display.** The player's `SeenActor.creature` (perception/seen.rs:41) is the body type, so
  `glyphs.rs:73` draws a brown `q`. The change plays the existing glyph morph (ui/morph_demo.rs).
  The status bar shows Bear-shaped. The message line still says "you" (phrase.rs:24).
- **Monsters react** by faction, which a form never changes. Rats ignore a rat through its layer's
  `kin_to`.
- **Saves.** Pinned, no shims. `underneath` is `#[serde(default)]` and skipped while `None`.
  Saves change: new ids enter the content fingerprint.
- **Monsters.** No creature content in these slices, but nothing needs rework later. Baleful
  polymorph is `afflict` with a form status on a creature, and `reshape`, `underneath`, and
  `faction()` already serve any actor. XP, loot, and level read the true type (class A, made
  explicit then).

## 9. Questions for the owner

| # | Question | Options | Recommendation |
|---|---|---|---|
| Q1 | Gear in a beast form | A stashed (on the reviewer's call; meld is dropped) · B falls to the floor | **A** |
| Q2 | Death in a timed form | A drop back to your body (NetHack) · B death is death | **B**: with A, every cast is a free second life |
| Q3 | Is a rat ignored? | A no · B through the curse's `kin_to vermin` layer | **B** |
| Q4 | Scores after a change of race | A keep yours · B move them by the races' adjustments | **A** |
| Q5 | The first template after the rat curse | vampiric · lycanthrope · fiendish · celestial · undead | **vampiric** (the creatures exist) |
| Q6 | **How permanent is the rat?** | A until cured: the temple's `cure` service (the rat can talk) and the `release` prayer use at `blessed` · B wears off after a long time (days, in data) · C permanent, and only from the player's own knowing choice, never a trap | **A**: lasting, always curable with gold, never softlocks |
| Q7 | **Bear shape's strength and owners** | HP by the caster's level against the bear's (§1) or by the spell's rank · from a grimoire for anyone, or the druid's class spell at level 1 and a harder grimoire for others | **level**; **the druid at level 1** (a class talent like Call of the forest, 04-druid.toml:44; the owner's call, since agents add no talents) and the grimoire for others |
| Q8 | **The blocked actions** | the §5 table, `drink` included | as tabled |

## 10. Slices (test-first, one behaviour per test)

| # | Slice | Red tests (`ascmearc-core`) | Docs, wiki, lang (en + fi) |
|---|---|---|---|
| 1 | **Form core**: `form`, `underneath`, `reshape`, the class C changes, body scores, HP | `hostile_kobold_still_attacks_bear_shaped_player`, `bear_shaped_player_keeps_alignment_side`, `shape_strikes_with_the_forms_attack`, `shape_keeps_hp_fraction`, `level_up_in_shape_adds_own_toughness`, `bear_shape_ending_under_rat_curse_leaves_a_rat`, `look_at_self_in_bear_shape_says_you` | spec/12-character.md "Body"; docs/dev/status-effects.md; status README; wiki/src/polymorph.md (incl. resistances follow the body) |
| 2 | **Stash and dormancy**: the stash, effect `needs`, the cache key | `bear_shape_strikes_with_claws_not_sword`, `third_hand_dormant_in_bear_shape`, **`third_hand_and_its_weapon_back_after_bear_shape`**, `gift_given_in_bear_shape_sheds_nothing`, `venom_toothed_bear_bite_poisons` | docs/dev/equipment.md, profane-gifts.md; wiki profane-gifts "Gifts that change your body"; Equipment-page snapshot |
| 3 | **Bear shape**: spell, status, *Resume your shape*, grimoire (Q7) | `resume_shape_ends_bear_shape`, `bear_shape_refuses_drink`, `bear_cannot_open_doors`, `bear_shape_hp_scales_with_level` | spec/11-magic.md, docs/dev/spells.md; generated wiki tables; spell, status, and ability lines en+fi; abilities-menu snapshot |
| 4 | **Change of race** and race `tags` | **`three_armed_dwarf_turned_goblin_keeps_third_hand`**, `race_change_moves_hp_base_by_race_difference`, `race_change_regrants_racial_talents`, `race_change_sets_race_eyes` | docs/dev/character-creation.md; wiki races.md; potion and trap lines en+fi |
| 5 | **Templates for any actor**: tree, loader, generic `bestow` | `template_refused_without_needs`, `template_on_a_kobold`, `template_pulls_alignment_once` | docs/dev/profane-gifts.md becomes the layers topic; spec/12 "Layers"; generated wiki table |
| 6 | **The rat curse** (Q6) | `rat_curse_form_is_a_rat`, `rats_ignore_the_rat_cursed`, `temple_cure_lifts_rat_curse`, `rat_cursed_can_still_chat` | docs/dev/traps.md; wiki traps and polymorph pages; lines en+fi |

Each slice runs `replay --create` and `--verify` on a form run. No golden: the glyph is a
`--capture` on the PR, and the morph is a clip.
