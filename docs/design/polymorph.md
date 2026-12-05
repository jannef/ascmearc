# Polymorph: species and layers

Design for #3022 (draft; merging approves it). Written against `origin/main` at 42000667c.
Every number lives in data. The game keeps them hidden, and the wiki states them exactly.

## Summary

The owner asked for two things. A druid should be able to turn into a bear for a while, and a
character should be changeable for good, into another race or into a rat. The owner then made a
general system the foundation: **a species with layers on top**, applied and removed ad hoc. Profane
gifts are layers too, and they survive a change of species ("a 3 armed dwarf polymorphing into a
goblin would still have 3 arms").

- **Species** is the base body: a player race (`races.toml`) or a creature type (`creatures/`).
- **Layers** are an ordered stack on top of the species: racial talents, birth-sign gifts,
  altar boons, profane gifts, and new D&D-style **templates** (vampiric, fiendish, ...). All of
  them are talents, and the stack already exists: `Actor::boons` (actor.rs:294), which
  `stars::grant` (stars.rs:25) reapplies on every change.
- **Effective body = species + layers, in order.** A layer's effect that needs a body part the
  species lacks (a hand, a slot) is **dormant**. It is not lost: it works again in a body that
  fits.
- **The switch is one field.** The player's actor already names a creature type
  (`Actor::creature`, actor.rs:132; `"player"` today), and 175 rules read their body through it.
  A **shape** sets that field to the form's type, and `race_of` (mod.rs:520) then answers
  `None`, so those rules fall back to the type. Nothing new is added to `Actor`.
- **Short-term:** a Transmutation spell, *Bear shape*, gives a timed status with `form = "bear"`.
  You can end it at will.
- **Permanent:** a change of race rewrites `CharacterSpec::race` (character.rs:144). A creature
  form, such as the rat, is a shape status that never eases. Prayer's restoration cures it.
- **New things, counted:** status fields `form` and `kin`; a `template` talent tree and a
  `templates/` directory; `rules/polymorph.toml`; `World::change_race`; one ability (*Resume your
  shape*); and the content (one spell, two statuses, a trap, a potion).

## 1. What a body is made of

| Part | Comes from | Today's reader |
|---|---|---|
| Glyph, colour, speed, natural attacks and their dice, natural armour, nose, ears, footsteps, weight, swims, opens_doors, tags | the **body type**: `"player"`, or the shape's type | `content.creature(actor.creature)`: `Actor::speed` actor.rs:475, `Actor::melee` actor.rs:1541, `glyphs.rs:73`, `Content::has_tag` tag.rs:36 |
| Size, carry, resistances, light-blindness, disease checks, rotten food | the **race**, or the shape's type when `race_of` answers `None` | `race_of` mod.rs:520, read by mod.rs:539/545, fight.rs:514/799/812/825, nightside.rs:31, disease.rs:86, eat.rs:395, pipe.rs:43, craft.rs:590 |
| Eyes | the race's profile (`WorldState::vision`, mod.rs:323), or the shape type's `vision` | `base_vision` eyes.rs:32 |
| Strength, Dexterity, Toughness | your own scores, or **in a shape the type's scores plus the `stat` effects of your layers** | `Actor::stats_with` actor.rs:529 |
| Intelligence, Willpower, Presence; skills, weapon skills, level, XP, spells, alignment, faith, memory, hunger | **always yours** | unchanged |
| Racial talents | layers of your **race**, kept in a shape | `racial::grants` racial.rs:24 |
| Level-up HP and mana, skill rolls, passive search, hunger, faith conversion, the craving | your **race** (in a shape too: you are still a dwarf underneath) | experience.rs:270, mana.rs:154, skill_roll.rs:76/148, search.rs:84, hunger.rs:35, convert.rs:34, craving.rs:66 |
| Faction and alignment side | **always the player's**: `Actor::faction` and `Actor::nature` ignore the shape | actor.rs:369, actor.rs:376 (the only two exceptions to the switch) |

**Maximum HP in a shape** = the shape's Toughness + your `hp_base` + the shape type's `base_hp` ×
`shape_hp_percent` (rules/polymorph.toml, 100), following `Actor::max_hp` (actor.rs:635). A
level-5 dwarf turned bear gets 18 + 42 more: a big bear. A rat (`base_hp` 0, Toughness 5) comes
out frail. **Current HP keeps its fraction of the maximum** at every change, in either direction.
This is the one rule that neither heals nor kills you at the change.

## 2. Layers: what already acts like a template

| Thing today | Held as | Becomes |
|---|---|---|
| Racial talents (Versatile, Glamour, Fade) | granted talents from `races.toml` `talents`, racial.rs:24 | the race's layers. A change of race swaps them through `stars::grant` |
| Birth-sign gifts | `Character::grants` character.rs:317 | layers, unchanged |
| Altar boons and flaws (Chosen, Forsaken) | `Actor::boons` | layers, unchanged |
| **Profane gifts** (50 in `profane/`) | talents of the `profane` tree, pushed onto `boons` (profane.rs:145) | layers, unchanged: they already survive any regrant |
| Ratfolk craving rows | talents given by `World::bestow` (fixtures/boons.rs:176) | layers, unchanged |
| Beornhama's Wakes (`world/health/wakes.rs`) | a unique item's power | **not a layer**: it belongs to the item |
| Raging, Hasted, other buffs | timed statuses | not layers. A timed change stays a status, and a shape is one |
| Undeath, lycanthropy, vampirism | **none exist** (only the `vampire` creatures) | new templates (§4) |

**The gifts that change the body** (wiki/src/profane-gifts.md "Gifts that change your body"), and
how each fits a new species:

| Gift | Body effect | In a body with hands and slots (any race) | In a beast shape (no hands, no slots) |
|---|---|---|---|
| Three-armed `extra_arm` | `opens_slot third_hand` | kept: the third hand holds as before | dormant. Its Presence −2 still counts |
| Prehensile-tailed `prehensile_tail` | `opens_slot tail` | kept | dormant (Willpower −1 counts) |
| Many-fingered `many_fingered` | `opens_slot extra_ring_1` | kept | dormant |
| Horned, Hoofed, Clawed, Wing-shouldered | `bars_slot` head / feet / hands / cloak | kept | the bar is moot. The other effects count (horns' `natural`, hooves' `kick_die`, wings' speed) |
| Clawed | `unarmed_die 8`, `unarmed_on_hit` bleeding | kept | dormant: the shape's own claws strike instead |
| Scaled, Thick-skulled, Glass-boned, Horned | `natural` | kept | added to the type's hide |
| Deep-eyed and its kin | `vision` | kept | betters the type's eyes, as a talent betters a race's (eyes.rs:52) |
| Tailed | `swimmer` | kept | kept |

**The dormancy rule.** A layer effect that names a slot (`bars_slot`, `opens_slot`) is dormant
while the body has no slots. One that needs a hand (`unarmed_die`, `unarmed_on_hit`, and weapon
effects, which have nothing to grip) is dormant while the body has no hands. The body's status
answers both questions from its own `blocks` (status/README.toml:38): it has no slots if it blocks
`wear`, and no hands if it blocks `wield`. So the data has one source of truth. The talents' sum
(`Talents::mods_cached`, talent.rs:244) skips the dormant effects, and `has_slot`
(body_slots.rs:23) answers false for a body without slots. Nothing is removed from `boons`, and
the next fitting body has it all back. **The named red test:** a dwarf with Three-armed, turned
goblin, still has the `third_hand` slot and what it held.

## 3. Equipment and actions in a shape

A shape status lists what the body cannot do in its existing `blocks`, so `World::refuse_blocked`
(buff.rs:39) refuses it with "You cannot read while bear-shaped." and no time is spent. The bear's
list (action ids of actions.toml): `read study scribe decipher cast wield wear body_armor ready
reload shoot throw pick_up open_chest unlock pick_lock light craft temper whittle salvage disarm
heal chat song steal open_door`.
- **Allowed:** step, melee, kick, stairs, eat, dig (claws), search, and **pray**. Prayer is never
  blocked, so there is always a way out (§5).
- **Doors:** a shape blocks `open_door` when its type does not `opens_doors`
  (creatures/README.toml:52), and a load check enforces it. A bear opens no doors.
- **Shops:** with `chat` and `pick_up` blocked, a beast cannot trade. A sapient shape could.
- **Gear melds** (Q1): what is worn or wielded stays in its slot but gives nothing. `Mods::worn`
  (mods.rs:388) skips the slots the body lacks. The pack is carried and cannot be used. Nothing
  moves, so nothing is lost on the way back. The Equipment page marks each slot `— (melded)`.

## 4. Templates (new content kind)

A template is a talent of a new `template` tree, held on `boons`, loaded like a profane gift
(profane/README.toml: `effects`, `excludes`, `replaces`, `undone`, `line`), plus:
- `needs`: the tags the species must carry ("vampiric" needs `breathing`). A template that does not
  fit is refused when given ("Nothing takes hold."). If it stops fitting after a shape, it is
  dormant until the body fits again (the same rule as §2).
- `alignment`: a one-time pull through `World::shift_alignment` (alignment.rs:90).
- `tags` (undead adds `undead` and takes away `breathing`). This needs an `Actor::has_tag` over the
  25 `has_tag` callers (tag.rs:36), so it waits for the first template that uses it. That template's
  issue counts the change.

Anything can give one through `World::bestow`: a creature's touch (an `on_hit` rider), a curse, a
god, an altar, an item, or a profane meal. Removal is `rescind` (profane.rs). Stacking and
conflicts reuse the gifts' rules: they stack in `boons` order, and `excludes` and `replaces` are
symmetric. **No template is built in the system slices.** Each is a content issue of its own once
the owner picks (Q5).

**What comes free:** a vampiric rat (a template on the shape; the rat's bite is the vampire's), a
bear-shaped dwarf who keeps Deep-eyed's darkvision and the dwarf's eye for stone (`passive_search`, read by race, search.rs:84), a three-armed
goblin, a scaled bear (+2 natural on its hide), a Twice-born druid who rises from a bear's death,
and a fiendish halfling who is still small.

## 5. Short-term shape: the bear

- **Spell:** `bear_shape`, *Bear shape*. School Transmutation, kind buff, shape self, resolution
  auto, components verbal and somatic, effect `{ status = "bear_shaped" }`. It grows like Haste
  (spells/haste.toml), and its difficulty is in data. Anyone can learn it from a grimoire.
- **Status** `bear_shaped`: `form = "bear"`, `max = 6`, `eases = 60` (a minute a degree), the
  `blocks` of §3, `start` and `end` lines. As it starts, `actor.creature` becomes `bear`. As it ends
  (`World::ended`, buff.rs:185), it goes back to `player`, and HP keeps its fraction both times.
- **It ends** when it eases away; at will, through the ability *Resume your shape* (in the
  abilities menu, registered in `ascmearc_core::ability`, offered only while a shape that eases
  lasts; it takes a turn); or at death (Q2).
- **The druid** later gets Bear shape from its class tree, as it gets Call of the forest
  (classes/04-druid.toml:44). Any further enhancement is a talent for the owner to add.

## 6. Permanent changes

| | Another race | A creature (the rat) |
|---|---|---|
| How | `World::change_race(race)`: a potion of polymorph (a random other race), a polymorph trap, a god, a quest | the status `rat_cursed`: `form = "rat"`, **no `eases`**, given by a trap, a curse, or a creature's touch |
| Species | `CharacterSpec::race` rewritten. `WorldState::vision` set to the new race's | the race stays, and the shape is the body (§1) |
| Racial layers | the old race's go and the new race's come (`stars::grant`) | the race's layers stay, with dormancy |
| HP and mana | `hp_base` moved by the races' difference: `hp` plus `hp ÷ 2` per level gained up to `hp_level` (experience.rs:270). `mana_base` the same way (mana.rs:154) | §1 rule |
| Scores and skills | yours (Q4) | §1 rule |
| Undone | only by another change (a race is never wrong to win as) | cured like Stiffening (`cured_by = ["restoration", "prayer"]`, status/050-stiffening.toml): prayer's `restoration` use, which is never blocked (no softlock: a world-caused trap needs a way out) |
| Sheet and graveyard | the new race. The record (statue.rs:42) keeps the race at death | the race. The sheet and the death screen name the shape from the status |

## 7. Perception, display, monsters

- The player's `SeenActor` carries `creature` (perception/seen.rs:41), and `glyphs.rs:73` draws that
  type's glyph. So a bear-shaped player is a brown `q` with no new perception field. The change
  plays the existing glyph morph (ui/morph_demo.rs, render/free_glyph.rs) from `@` to `q`.
- Look mode and the message line still call the player "you". The status bar shows the status name
  (Bear-shaped). The character sheet shows the shape's scores as the rules read them.
- **Do monsters react?** Faction stays the player's (actor.rs:369), so every hostile stays hostile.
  The option (Q3): a shape status names `kin = "vermin"`, which reuses `kin_to`
  (allies/beast_friend.rs:14). Rats leave the rat alone until it bites one of them.

## 8. Saves

Saves are pinned to the version, with no shims. A shape is a status plus `actor.creature`, and
layers are `boons`, so saves gain no new field. One load check confirms the player's `creature`
agrees with their shape status (or is `player`). Saves change: the new status, talent, and
template ids enter the content fingerprint.

## 9. Monsters

Smallest answer: **creatures are not polymorphed in these slices.** Creatures can already hold
talents (`Actor::talents`), so a template on a creature is a legend-entry or spawn field for the
first template that wants it. A hex that turns a foe into a rat (baleful polymorph: `actor.creature`
swapped, `faction_override` keeping its side, charm.rs:81) is a later issue if the owner wants it.

## 10. Questions for the owner

| # | Question | Options | Recommendation |
|---|---|---|---|
| Q1 | Gear in a beast shape | A melds (stays, gives nothing) · B falls to the floor (the gifts' `shed`, body_slots.rs) · C keeps working | **A**: nothing lost, nothing gained, nothing to pick up 20 times |
| Q2 | Death in a timed shape | A you drop back to your body at the HP fraction you changed with (NetHack) · B death is death | **A** for shapes that ease only. A rat curse kills for real |
| Q3 | Is a rat ignored? | A no disguise · B the shape's `kin` tag (rats ignore the rat until it attacks) | **B**: one status field on an existing rule, and emergent |
| Q4 | Scores after a change of race | A keep yours · B move them by the difference of the races' adjustments (dice averaged) | **A**: the scores are trained and yours |
| Q5 | The first templates | vampiric (the vampires' bite) · lycanthrope (needs a were-creature) · fiendish · celestial · undead | **vampiric**: the creature exists, and it shows `needs` and `alignment` |

## 11. Slices (test-first, one behaviour per test)

| # | Slice | Red tests (`ascmearc-core`) | Docs, wiki, lang (en + fi) |
|---|---|---|---|
| 1 | **The switch**: status `form`; start and end swap `actor.creature`; `race_of` `None` in a shape; `base_vision`; body scores; HP fraction; faction and nature kept; the load check | `shape_strikes_with_the_forms_attack`, `shape_keeps_hp_fraction`, `shape_keeps_mind_scores`, `shape_body_stats_add_layer_stats`, `player_keeps_faction_in_shape`, `shape_end_restores_player_type` (all through `afflict:`) | spec/12-character.md "Body"; docs/dev/status-effects.md; status README; wiki/src/polymorph.md |
| 2 | **Dormant layers and meld**: `has_slot`, `Mods::worn`, `mods_cached` asking the body | `third_hand_dormant_in_bear_shape`, `clawed_dormant_in_bear_shape`, `bear_shape_melds_worn_armour`, `melded_armour_back_after_shape` | docs/dev/equipment.md, profane-gifts.md; wiki equipment and profane-gifts pages; `— (melded)` en+fi; screen snapshot of the Equipment page |
| 3 | **Bear shape**: the spell, the status, *Resume your shape*, the grimoire | `resume_shape_ends_bear_shape`, `bear_shape_blocks_reading`, `bear_cannot_open_doors`, `prayer_allowed_in_shape` | spec/11-magic.md; docs/dev/spells.md; wiki spells and status tables (generated); spell, status, and ability lines en+fi; abilities-menu snapshot |
| 4 | **Change of race**: `World::change_race`, potion of polymorph, the trap | **`three_armed_dwarf_turned_goblin_keeps_third_hand`**, `race_change_moves_hp_base_by_race_difference`, `race_change_regrants_racial_talents`, `race_change_sets_race_eyes` | spec/12-character.md; docs/dev/character-creation.md; wiki races.md; potion and trap lines en+fi |
| 5 | **The rat curse**: `rat_cursed`, its trap, `kin` (if Q3 B) | `rat_curse_never_eases`, `restoration_prayer_ends_rat_curse`, `rat_shape_is_kin_to_vermin` | docs/dev/traps.md; wiki traps and status pages; lines en+fi |
| 6 | **Templates**: the tree, the loader (`needs`, `alignment`), the first template (Q5) | `template_refused_without_needs`, `template_dormant_in_unfitting_shape`, `template_pulls_alignment_once` | spec/12-character.md "Layers"; docs/dev/profane-gifts.md becomes the layers topic; wiki generated table |

Each slice runs `replay --create` then `--verify` on a shape run. No golden: the glyph change is a
`--capture` on the PR, and the morph is a clip.
