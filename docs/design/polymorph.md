# Polymorph: species and layers

Design for #3022 (draft; merging approves it). Written against `origin/main` at 42000667c. The
owner's answers of 2026-12-05 are folded in: two kinds of change, melding and dropping, death is
death, no undoing a permanent change, and hostile polymorph. Every number lives in data. The game
keeps them hidden, and the wiki states them exactly.

## Summary

- **Effective body = species + layers, in order.**
  - The species is a player race or a creature type.
  - The layers are racial talents, birth-sign gifts, boons, profane gifts, and new **templates**.
    All of them are talents on `Actor::boons` (actor.rs:294), which `stars::grant` (stars.rs:25)
    reapplies. Layers carry over to every body: a three-armed dwarf turned goblin still has three
    arms.
- **The body type is `Actor::creature`** (actor.rs:132). 175 readers already follow it (§2). Four
  readers change so a changed player stays the player: `faction`, `nature`, `race_of`, and
  `ate_corpse`. The rule: a player is known by `ActorKind`, never by the creature id.
- **Temporary polymorph is a timed status with `form`.**
  - It comes from a spell (*Bear shape*) or a hostile caster below a level in data (a sheep spell).
  - Everything carried **melds** into the shape and gives nothing: no pack, no consumables,
    nothing picked up.
  - All of it comes back when the status ends.
  - One new `Actor` field, `underneath`, holds the true type and the melded stacks while a form
    lasts.
  - **Death in a shape is death.**
- **Permanent polymorph is a real change of species.** It is not a status, and it is never undone:
  it is a build opportunity.
  - It comes from a potion, a trap, a god, or a hostile caster at or above the level.
  - What the new body has no slot for drops to the ground. Then the heaviest stacks drop until the
    load is under the carry limit.
  - Level, skills, talents, and layers stay, so a level-60 rat plays on and may still win (§7
    lists the open notes on the win path).
- **New things, counted:**
  - `Actor::underneath`
  - the status field `form`
  - `rules/polymorph.toml`, which holds the beast body's blocks, the HP percent, the hostile
    level, and the kin table
  - the `template` tree and `templates/`
  - optional `tags` on races and optional `needs` on gift effects
  - `World::reshape`, `World::change_species`, and an actor-generic `World::bestow`
  - one ability, *Resume your shape*
  - content: the spell, two statuses, a potion, and a trap

## 1. The body

| Part | Comes from | Reader |
|---|---|---|
| Glyph, speed, natural attacks and their dice, hide, ears, nose, footsteps, weight, swims, innate regen, immunities, blood, type tags | the **body type** | follows `actor.creature` already (§2, B) |
| Size, carry, resistances, light-blindness, rotten food, disease checks | the race; with a creature body, the type | `race_of` (mod.rs:520), **changed**: a race only while the true type is the `player` type and no form lasts. A bear-shaped dwarf loses the dwarf's resistances; the wiki says so |
| Eyes | the race's profile, or the type's | `base_vision` (eyes.rs:32), **changed**; layers better them (eyes.rs:52) |
| Strength, Dexterity, Toughness | your scores. **In a temporary form:** the form's scores plus your layers' `stat` effects | only `stats_with` (actor.rs:529), **changed**. `raised_stats` (actor.rs:521) stays yours, and level-up HP reads it (experience.rs:277), so levels gained in a form add your own Toughness |
| Mind scores, skills, level, XP, spells, alignment, faith, hunger | **always yours** | unchanged |
| Faction, alignment side | the player's, always; a creature's true type | actor.rs:369/376, **changed**: `ActorKind::Player` reads `ids().player`; a creature reads `underneath`, else `creature` |

**`World::reshape(actor)`** runs whenever a form begins or ends (`afflict`, `World::ended`
buff.rs:185) and after a permanent change. The body type is the last form status in `effects`
(`Effects::add` keeps their order, status.rs:171), else the true type. So a bear shape that ends
under a hostile rat form leaves a rat. `reshape` also does three things:
- sets or clears `underneath`, melding or restoring gear;
- rescales current HP to keep its fraction of the maximum;
- drops the cached talent sum, whose key now includes the body (talent.rs:244).

**A beast body** is a type without the `sapient` tag (creatures/README.toml: "thinking, speaking
kinds"). It has no hands and no slots, and the `[beast] blocks` of rules/polymorph.toml apply
through `World::refuse_blocked` (buff.rs:39). A sapient type and every race have hands and the
usual slots. A gift effect may declare `needs = "slots"` (the default for `bars_slot` and
`opens_slot`, and nothing for every other effect); it is dormant in a body without slots and comes
back in one with them. Nothing leaves `boons`.

## 2. Every reader of the type (the sweep)

I grepped every `content.creature(x.creature)`, every other content call on `x.creature`, every
`has_tag(x.creature)`, and every `"player"` and `ids().player` check outside tests.

| Class | Decision | Sites |
|---|---|---|
| **A. A creature's own action or a creature target** (never the player) | none | ai.rs:343/399/549/658, creature_cast.rs (6), aura.rs (4), gaze.rs, breath.rs, blink.rs, summon.rs (3), snatch.rs (3), spin.rs, split.rs, creature_burst.rs, hurl.rs, knock_away.rs, lurk.rs, unseen.rs:180/264, rooted.rs, surprise.rs:96 and notice.rs:317 (gated on `ActorKind::Creature`), rod.rs:244 (the area leaves out the player, rod.rs:234), actors.rs:148 (disguises are `hides` creatures), fight.rs:1535/1580 (`creature_dies`, the only `leave_corpse`), devour.rs:38, crystal.rs:193, curse.rs:126, material_drops.rs:20, loot.rs:112/148/154, malison.rs:39, sacrifice.rs:188, sign_picks.rs:124, pilfer.rs:88, dummy.rs:34, stair_followers.rs:62/72, pit.rs:128, endless.rs:137, tame.rs, charm.rs, companion.rs (7), ally.rs (3), beast_friend.rs:24/52, the allies' names (heal.rs:138, kept.rs, character_screen.rs:256), alignment.rs:77 (shopkeepers) |
| **B. The body: follows the type** | intended | actor.rs:476 (speed), 737/750 (hide), 986 (resistances when race is None), 1115 (ears), 1542/1553 (attacks), 1773 (a type's throw), 1851 (weight); fight.rs:373; attacks.rs:189 (character sheet); schedule.rs:102/128/130/194/333; swim.rs:100; noise.rs:468/517/657; status.rs:110/378/414; fear.rs:94; disease.rs:62; dark_face.rs:42; bleed.rs:94; corrode.rs:105; unseen.rs:72/86/122; ambush.rs:122/151/158; light/cache.rs:294; web.rs:161/162/164; zone.rs:485; spell_rule.rs:65/73/362/363; heal_harm.rs:47; shrive.rs:38; smite.rs:156/203/236/266; burden.rs:230; mod.rs:546; actor.rs:1026; display: glyphs.rs:73, seen.rs:169/175/181, below.rs:57/63, effects.rs:309, creature_particles.rs:206, truth.rs:93, dev.rs:132 |
| **C. Must stay the player or the true type** | **changed in slice 1** | `faction` actor.rs:371, `nature` actor.rs:379, `race_of` mod.rs:520, `ate_corpse` alignment.rs:189 (`player().creature` becomes `ids().player`) |
| **D. Keyed on `ActorKind` or the player id** | safe | phrase.rs:24 ("you"), `level_of` fight.rs:1236, `holder_level` resource.rs:89, every `"player"` id check (load time), `ids().player` in outcome.rs:553, hoard.rs:105, encounter.rs:648, den.rs:165, truth.rs:1656 |
| **E. Look mode on the player's own cell** | to test | look.rs:528/575/593; slice 1 adds `look_at_self_in_bear_shape_says_you` |

## 3. Layers

| Today | Held as | Under this design |
|---|---|---|
| Racial talents | races.toml `talents`, racial.rs:24 | the race's layers. They go with the race on a permanent change and stay in a temporary form |
| Birth-sign gifts, altar boons, craving rows | `Character::grants`, `boons`, `World::bestow` (fixtures/boons.rs:176) | layers, unchanged |
| **Profane gifts** | `profane` talents on `boons` (profane.rs:145) | layers. They carry over to every body |
| Beornhama's Wakes | an item's power (health/wakes.rs) | not a layer |
| Undeath, lycanthropy, vampirism | none exist | templates |

| Gift | In another race | In a beast body |
|---|---|---|
| Three-armed (`opens_slot third_hand`, Presence −2) | kept, and the third hand keeps what it held | slot dormant (its weapon melds and comes back, or drops on a permanent change); Presence −2 counts |
| Prehensile-tailed (Willpower −1); Many-fingered (Dexterity −1) | kept | slot dormant; the score counts |
| Horned, Hoofed, Clawed, Wing-shouldered (`bars_slot`) | kept | the bar is moot; horns' hide, hooves' `kick_die`, and wings' speed count |
| Clawed (`unarmed_die 8`, bleeding) | kept | the die is moot (the type's natural attack takes over, actor.rs:1542); the bleed rides the claws |
| **Venom-toothed** (`unarmed_on_hit poisoned`) | kept | kept: the bite poisons |
| Scaled, Thick-skulled, Glass-boned (`natural`); Deep-eyed (`vision`); Tailed (`swimmer`) | kept | kept |

**Templates** are talents of a new `template` tree on `boons`, loaded like a gift (`effects`,
`excludes`, `replaces`, `undone`, `line`). They add two fields:
- `needs`: body tags the template fits. The body's tags are the type's, plus a race's new optional
  `tags`, plus the layers'. A template that does not fit is refused; one that stops fitting is
  dormant.
- `alignment`: a one-time pull, `World::shift_alignment` (alignment.rs:90).

`World::bestow(actor, id)` and `rescind` become actor-generic: the player's reruns `stars::grant`,
and a creature's writes its own `boons`. Tags a template adds (undead) need `Actor::has_tag` over
the 25 callers (tag.rs:36), which waits for the first template that adds tags.

**Combinations that come free:**
- a vampiric rat
- a bear-shaped dwarf with Deep-eyed's darkvision
- a three-armed goblin
- a venom-toothed bear
- a fiendish halfling, still small

**What keeps them sane:** `needs`, the symmetric `excludes`, dormancy, and one form at a time.

## 4. Temporary polymorph

- **Melding.** As a form begins, `reshape` moves every stack carried (worn, wielded, and the pack)
  into `underneath`, with its slot. While it lasts, no reader sees them, so they give nothing.
  There is no pack. `[temporary] blocks` add `pick_up`, `drop`, and `drink` to the body's.
- **The way back.** As the form ends, everything melded comes back and is re-equipped. Then
  `shed_unworn` (body_slots.rs:71) runs once, so a gift given in the form settles on the way back.
- **HP.** Maximum = the form's Toughness + your `hp_base` + the form's `base_hp` × min(1, your
  level ÷ the form's `level`) × `form_hp_percent` (100). A level-3 caster gets a quarter of the
  bear's 42. Current HP keeps its fraction at both changes.
- **Death in a shape is death.**
- **Bear shape.**
  - The spell `bear_shape`: Transmutation, buff, self, auto, verbal and somatic. It grows like
    Haste (spells/haste.toml).
  - The status `bear_shaped`: `form = "bear"`, `max = 6`, `eases = 60`.
  - It ends when it eases away, at will through *Resume your shape* (registered in
    `ascmearc_core::ability`, offered while a form lasts, a turn's time), or by death.
  - Who gets it: Q7.

## 5. Permanent polymorph

`World::change_species(actor, species)` is a real change, never a status, never undone.

| Step | Into a race | Into a creature type |
|---|---|---|
| Species | `CharacterSpec::race` rewritten (character.rs:144); `WorldState::vision` set to the race's eyes | `actor.creature` set to the type for good; `race_of` then answers `None` |
| Racial layers | the old race's go and the new race's come | the old race's go; the type brings none |
| HP, mana | `hp_base` and `mana_base` moved by the races' difference: `hp`, plus `hp ÷ 2` per level gained up to `hp_level` (experience.rs:270, mana.rs:154) | the race's part taken out and the type's `base_hp` and `mana` put in; later levels add no race HP (experience.rs:270 reads 0 without a race) |
| Scores | yours (Q4) | Strength, Dexterity, and Toughness become the type's plus your layers' `stat` effects, then train as yours (Q4); the mind scores stay |
| Gear | 1. what is worn in a slot the body lacks drops to the ground; 2. then, while over the carry limit (`burden::limit`, burden.rs:218, by the new size and Strength), the heaviest stack drops, until under it | same; a beast body has no slots, so everything worn drops |
| Kept | level, XP, skills, talents, layers, spells (a beast cannot cast them), faith, alignment | the same |
| Record | the graveyard's `Fallen::race` (statue.rs:42) holds the species, so a rat is "Brakka the giant rat" (`words` falls back to the type's name) | the same |

Sources: a potion of polymorph (a random race), a polymorph trap, a god's gift, and hostile
polymorph at or above the level (§6).

## 6. Hostile polymorph

A creature's spell or rider names `polymorph = { into = "rat" }`. It is resisted like any rider
(`rider_check`, status/README.toml). By the caster's level against `[hostile] permanent_level`
(rules/polymorph.toml, 40 as a first guess):
- **Below it, it is temporary.** It gives the status `polymorphed`: `form` from the rider,
  `eases` in data (a sheep: a minute). It melds gear like any form. Death in it is death.
- **At or above it, it is permanent.** `World::change_species` is applied, with the drops of §5.
  The run goes on. The message line says "The lich turns you into a giant rat."

No creature casts it in these slices. Slice 6 adds the mechanism and one caster for its test.

## 7. Perception, monsters, saves, the win

- **Display.** The player's `SeenActor.creature` (perception/seen.rs:41) is the body type, so
  `glyphs.rs:73` draws the bear's `q` or the rat's `r`. The change plays the existing glyph morph
  (ui/morph_demo.rs). The message line still says "you" (phrase.rs:24).
- **Monsters** react by faction, which never changes (§1). Kinship is Q3.
- **Saves.** Pinned, no shims. `underneath` is `#[serde(default)]` and skipped while `None`. Saves
  change.
- **Creatures** get no polymorph content here. `reshape`, `underneath`, `faction`, and `bestow`
  serve any actor, so a player's polymorph spell later needs no rework.
- **The win with a beast body (open notes for the owner, not fixes).** The Ascmearc's victory is
  `depart` at Beorggeat carrying `unique:ducal_ring` (campaigns/ascmearc/data/endings/beorggeat.toml:25),
  which the duke carries (first-victory.md §4). `depart` is a `stairs` action (buff.rs:64), and
  the ring is reached by killing the duke and picking it up. With the §8 table, a permanent beast
  keeps melee, `stairs`, `pick_up`, and the pack, so the path stays open. Three things are not
  checked:
  1. Whether the way to the hall needs `unlock` or `climb` that a beast lacks. `kick` and `dig`
     are the ways round, so the hall's doors need checking.
  2. Whether a beast can carry the ring if its carry limit is tiny.
  3. That stealing the ring (`steal`) is blocked, though killing the duke is not.

## 8. Questions for the owner

| # | Question | Options | Recommendation |
|---|---|---|---|
| Q3 | Do rats ignore a rat? | A no · B a body is kin to its type's group by a table in rules/polymorph.toml (`vermin = "vermin"`), read through `kin_to` (talents/README.toml:171, `beast_friend::calms`) until you attack one | **B**, for both kinds |
| Q4 | Scores after a permanent change | race → race: A keep yours · B move them by the races' adjustments. Into a type: A the type's body scores (§5) · B keep yours | **A and A**: a race keeps the trained scores, and a rat has a rat's body |
| Q5 | The first template | vampiric · lycanthrope · fiendish · celestial · undead | **vampiric** (the creatures exist) |
| Q7 | Bear shape's strength and owners | HP by your level against the bear's (§4) or by the spell's rank · anyone from a grimoire, or the druid's class spell at level 1 and a harder grimoire for others | **level**; **the druid at level 1** (a class talent, like Call of the forest at 04-druid.toml:44: the owner's call, since agents add no talents) |
| Q8 | What a beast body may do (one list in rules/polymorph.toml) | the table below | as tabled |

| Action (actions.toml) | Beast body (both kinds) | A temporary form adds |
|---|---|---|
| step, wait, hold_back, stairs, melee, kick, search, pray, eat, climb, dig, forage, intimidate, open_door, close_door, pick_up, drop | allowed | `pick_up`, `drop`, `drink` blocked; eating only from the floor |
| drink | allowed (lapping) | blocked |
| chat (shops, services, quests) | blocked | — |
| cast, read, study, scribe, decipher, wield, wear, body_armor, ready, reload, shoot, throw, light, hood, open_chest, unlock, pick_lock, craft, temper, whittle, salvage, gather, disarm, heal, song, steal, tame, throw_voice, call_familiar | blocked | — |

## 9. Slices (test-first, one behaviour per test)

| # | Slice | Red tests (`ascmearc-core`) | Docs, wiki, lang (en + fi) |
|---|---|---|---|
| 1 | **Body core**: `form`, `underneath`, `reshape`, the class C changes, body scores, beast blocks | `hostile_kobold_still_attacks_bear_shaped_player`, `bear_shaped_player_keeps_alignment_side`, `shape_strikes_with_the_forms_attack`, `level_up_in_shape_adds_own_toughness`, `bear_shape_ending_under_rat_form_leaves_a_rat`, `beast_body_refuses_reading`, `look_at_self_in_bear_shape_says_you` | spec/12-character.md "Body"; docs/dev/status-effects.md; wiki/src/polymorph.md (resistances follow the body); refusal lines en+fi |
| 2 | **Meld**: the melded stacks, `[temporary] blocks`, effect `needs`, the cache key | `bear_shape_strikes_with_claws_not_sword`, `melded_armour_gives_nothing`, `shape_refuses_pick_up`, `third_hand_dormant_in_bear_shape`, **`third_hand_and_its_weapon_back_after_bear_shape`**, `gift_given_in_bear_shape_sheds_nothing`, `venom_toothed_bear_bite_poisons` | docs/dev/equipment.md, profane-gifts.md; wiki profane-gifts "Gifts that change your body"; Equipment-page snapshot |
| 3 | **Bear shape**: spell, status, *Resume your shape*, HP (Q7) | `resume_shape_ends_bear_shape`, `shape_keeps_hp_fraction`, `bear_shape_hp_scales_with_level`, `death_in_bear_shape_ends_the_run` | spec/11-magic.md, docs/dev/spells.md; generated wiki tables; spell, status, and ability lines en+fi; abilities-menu snapshot |
| 4 | **Permanent change**: `change_species`, the drops, race `tags`, the potion and the trap | **`three_armed_dwarf_turned_goblin_keeps_third_hand`**, `race_change_moves_hp_base_by_race_difference`, `race_change_regrants_racial_talents`, `species_change_drops_what_has_no_slot`, `species_change_drops_heaviest_over_limit`, `rat_keeps_level_and_skills`, `fallen_rat_is_named_by_type` | docs/dev/character-creation.md, burden.md; wiki races.md and polymorph.md; potion, trap, and drop lines en+fi |
| 5 | **Templates for any actor**: tree, loader, generic `bestow`, the first template (Q5) | `template_refused_without_needs`, `template_on_a_kobold`, `template_pulls_alignment_once` | docs/dev/profane-gifts.md becomes the layers topic; spec/12 "Layers"; generated wiki table |
| 6 | **Hostile polymorph** and kinship (Q3) | `low_level_polymorph_is_timed`, `high_level_polymorph_changes_species`, `rats_ignore_a_rat` | docs/dev/status-effects.md; wiki polymorph.md; lines en+fi |

Each slice runs `replay --create` and `--verify` on a polymorph run. No golden: the glyph is a
`--capture` on the PR, and the morph is a clip.
