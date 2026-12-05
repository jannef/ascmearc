# Polymorph: species and layers

**Approved by the owner, 2026-12-05.** Design for #3022. Written against `origin/main` at
42000667c, with the owner's answers on #3023 folded in. Every number lives in data. The game keeps
them hidden, and the wiki states them exactly.

## Summary

- **Every species has a racial table.** A player race has one in races.toml. Every creature type
  gets one too: it is derived from the creature data at load time (§1), in the same shape as a
  race's (stat modifiers, size, eyes, hide, resistances, HP, mana, kin).
- **Effective body = species table + layers, in order.** The layers are racial talents, sign
  gifts, boons, profane gifts, and **templates**, all of them talents on `Actor::boons`
  (actor.rs:294) that `stars::grant` (stars.rs:25) reapplies. Layers carry over to every body: a
  three-armed dwarf turned goblin keeps three arms.
- **The body type is `Actor::creature`** (actor.rs:132), and 175 readers follow it (§2). Four
  readers change so a changed player stays the player: `faction`, `nature`, `race_of`, and
  `ate_corpse`. A player is known by `ActorKind`, never by the creature id.
- **Temporary polymorph** is a timed status with `form`.
  - The form's table stands in for your race's table, and everything carried melds: it gives
    nothing, and there is no pack and no picking up.
  - All of it comes back when the status ends. Death in a shape is death.
  - The druid's level-1 spell *Bear shape* and the hostile spell *Sheep* are the first two.
- **Permanent polymorph** is a real change of species, never undone: a build opportunity.
  - The new table replaces the old race's.
  - Items with no slot in the new body drop, then the heaviest stacks drop until the load is under
    the carry limit.
  - Level, skills, talents, and layers stay.
- **Half-elf** becomes human plus a *half-elf* template, the first template.
- **Kin ignore you.** A body is kin to its type's group, through a `kin_to` layer.
- **Every body can take the stairs.**
- **New things, counted:**
  - `Actor::underneath` and `Character::species`
  - the status field `form`, and the `template` tree with `templates/`
  - `Content::species`, the derived tables
  - `rules/polymorph.toml`: the derivation's percents, the beast body's blocks, and the kin table
  - optional race `tags` and `lineage` fields, and an optional `needs` on gift effects
  - `World::reshape`, `World::change_species`, and an actor-generic `World::bestow`
  - one ability, *Resume your shape*
  - content: two spells, two statuses, one creature (the sheep), a potion, and a
    trap

## 1. Racial tables for every species

**`Content::species(id)`** returns a race's `RaceDef` as written. For a creature type it returns
one **derived at load** (`content/species.rs`), once per type, in data order. It is deterministic
and needs no build step and no committed file. A creature with a `race` field (28 do: drow,
duergar, human) uses that race's table instead.

| Race field | Derived from the creature type |
|---|---|
| `stats` (each of the six) | the type's score − `AVERAGE` (10, stats.rs:30) × `stat_percent` (rules/polymorph.toml `[derive]`, 100) |
| `size`, `vision`, `natural`, `resist`, `light_blind` | the type's own fields |
| `hp`, `mana` | the type's `base_hp` and `mana` × `hp_percent` and `mana_percent` (25, rounded half up) |
| `eats_rotten`, `disease_check`, `search`, `passive_search` | none (defaults) |
| `talents` | the kin talent of its group (`[derive] kin`: `vermin = "kin_vermin"`, `beast = "kin_beast"`, ...); each kin talent is one `kin_to` effect (talents/README.toml:171) |
| `skills`, `kit`, `age`, `potential`, `hunger`, `experience`, `faith` | not used: they act only when a character is made |

Natural attacks, speed, glyph, swims, and tags are not table fields: they are the body type's,
read through `actor.creature`.

| Species | Str | Dex | Tou | Int | Wil | Pre | Size | Eyes | HP | Kin |
|---|---|---|---|---|---|---|---|---|---|---|
| bear (bear.toml) | +11 | +1 | +8 | −8 | +2 | −4 | medium | low light | 11 | beast |
| giant rat (rat.toml) | 0 | +7 | −5 | −9 | +2 | −6 | small | low light | 0 | vermin |
| goblin (goblin.toml, no `race`) | +1 | +2 | −4 | −2 | −2 | −4 | small | darkvision | 0 | — |
| sheep (new sheep.toml: 8/9/8/2/6/6, `base_hp` 4) | −2 | −1 | −2 | −8 | −4 | −4 | medium | normal | 1 | beast |

**How a table applies.** Your **base score** is your score minus your race's `stats` adjustment.
A dice adjustment counts at its average, rounded half up. The base keeps everything you trained
and every hand-out.
- **Permanently:** your score becomes base + the new table's modifier, within 1 to 40.
  `hp_base` and `mana_base` move by the tables' difference: `hp`, plus `hp ÷ 2` per level gained up
  to `hp_level` (experience.rs:270), and the same for mana (mana.rs:154).
- **In a form:** the same sum, but only in `stats_with` (actor.rs:529), the effective scores. Your
  stored scores and `raised_stats` (actor.rs:521) stay yours, and level-up HP reads them
  (experience.rs:277), so a level gained as a bear adds your own Toughness. Maximum HP follows the
  form's Toughness, and current HP keeps its fraction at both changes.
- **The player's body readers** (`race_of`, mod.rs:520, changed) answer with the **body's table**:
  - in a form, the form's;
  - otherwise the species', which is `Character::species` (a creature type taken for good) or the
    race.

  Size, carry, resistances, light-blindness, eyes (`base_vision` eyes.rs:32), and hide follow from
  that. Level-up HP and mana, hunger, and skill rolls read the species' table, not a temporary
  form's.

**`World::reshape(actor)`** runs whenever a form begins or ends (`afflict`, `World::ended`
buff.rs:185) and after a permanent change. The body type is the last form status in `effects`
(`Effects::add` keeps their order, status.rs:171), else the true type. `reshape` also does three
things:
- sets or clears `underneath` (the true type and the melded stacks), for any actor;
- rescales current HP;
- drops the cached talent sum, whose key now includes the body (talent.rs:244).

**A beast body** is a type without the `sapient` tag. It has no hands and no slots, and
`[beast] blocks` of rules/polymorph.toml apply through `World::refuse_blocked` (buff.rs:39). A gift
effect may declare `needs = "slots"` (the default for `bars_slot` and `opens_slot`); it is dormant
in a body without slots. Nothing leaves `boons`.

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
`excludes`, `replaces`, `undone`, `line`), with two more fields:
- `needs`: the body tags it fits. The body's tags are the type's, plus a race's new optional
  `tags`.
- `alignment`: a one-time pull (`World::shift_alignment`, alignment.rs:90).

`World::bestow(actor, id)` and `rescind` become actor-generic. For the player they rerun
`stars::grant`; for a creature they write its own `boons`. Tags that a template adds (undead) wait
for the first template that needs `Actor::has_tag` over the 25 callers (tag.rs:36).

**Combinations that come free:**
- a vampiric rat
- a bear-shaped dwarf with Deep-eyed's darkvision
- a three-armed goblin
- a venom-toothed bear
- a half-elven sheep

**What keeps them sane:** `needs`, the symmetric `excludes`, dormancy, and one form at a time.

### The first template: half-elf

`half_elf` stays in races.toml as a **lineage**, `lineage = { race = "human", template =
"half_elf" }`. It is offered at creation as now. A character made from it is a human (`spec.race =
"human"`) given the template. Its fields go to three places:

| Half-elf field (races.toml:154) | Goes to |
|---|---|
| `vision = "low_light"`, `skills spot`, `weapon_skills bows 10`, `hunger 90`, `experience 105`, `mana 6` | the **template's effects**, a layer that carries over to any body: `vision`, `skill`, `weapon_values`, `hunger_percent −10`, `xp_percent −5`, `max_mana_per_levels`. The rule against effects that cannot be taken back cleanly (profane/README.toml) is for gifts; a template is never taken back |
| `stats dex +1, presence 1d2` | the template's `stat` hand-outs (+1, +2, the dice at their rounded average) |
| `age`, `faith`, `faiths`, `kit`, `potential`, `potential_percent`, `optional_skills bluff`, `description`, names | the **lineage row**: read at creation only, over human's |

The readers keyed by `half_elf` read the lineage: names.toml:20, familiars.toml:49,
companions.toml:24, background/01-parents.toml (21/65/141/169), and talents/diplomat.toml:6
(`needs race`). A character's lineage is its race, or the lineage whose template it holds.
**Saves:** pinned and with no shim, so a half-elf saved before the change is not carried over.
Graveyard records of `half_elf` still name it, because the lineage keeps its lexicon line.

## 4. Temporary polymorph

- **Taking it.** A timed status with `form`. `reshape` stashes everything carried (worn, wielded,
  and the pack) in `underneath`. It is melded: no reader sees it, so it gives nothing. There is no
  pack. `[temporary] blocks` add `pick_up`, `drop`, and `drink`, and eating is only from the floor.
- **The way back.** Everything comes back and is re-equipped. Then `shed_unworn` (body_slots.rs:71)
  runs once, so a gift given in the form settles on the way back.
- **Death in a shape is death.**
- **Bear shape** is a druid class spell at level 1: a talent `bear_shape` with a `spell` effect,
  listed at `level = 1` in classes/04-druid.toml, as Call of the forest is at :44.
  - The spell is Transmutation, buff, self, auto, verbal and somatic, `{ status = "bear_shaped" }`,
    growing like Haste.
  - The status is `form = "bear"`, `max = 6`, `eases = 60`.
  - The bear's table (§1) gives Strength +11 and Toughness +8 over your base.
  - It ends when it eases away, at will through *Resume your shape* (registered in
    `ascmearc_core::ability`, a turn's time), or by death.
  - Balance is left for later. **Follow-up if it is too strong:** a weaker first form, the bear
    later.

## 5. Permanent polymorph

`World::change_species(actor, species)`: a race or a creature type. It is never a status and never
undone. Sources: a potion of polymorph (a random race) and a polymorph trap.

| Step | What happens |
|---|---|
| Species | A race: `spec.race` rewritten (character.rs:144). A creature type: `Character::species` set, and `actor.creature` the type for good |
| Table | the old race's is replaced by the new one's (§1): scores, `hp_base`, `mana_base`, eyes, and size |
| Layers | the old race's talents go, and the new table's come (its kin talent for a type); gifts and templates stay |
| Gear | 1. what is worn in a slot the body lacks drops to the ground (a beast has none); 2. while over the carry limit (`burden::limit`, burden.rs:218), the heaviest stack drops |
| Kept | level, XP, skills, talents, spells (a beast cannot cast), faith, alignment |
| Record | `Fallen::race` (statue.rs:42) holds the species; `words` falls back to a type's name: "Brakka the giant rat" |

A rat that cannot carry what it wants can grow stronger: eating fresh corpses gives stat training
marks (`on_eat.train`, creatures/README.toml:403).

## 6. Hostile polymorph: Sheep

One spell, built simply. Balance comes later.
- `sheep`: Transmutation, hex, ray. It gives the status `sheeped`: `form = "sheep"`, `eases` in
  data. Casters hold it in their `spells` list. The player may learn it from a grimoire too.
- It is resisted as a creature's spells are. On the player, it melds gear like any form. On a
  creature, `reshape` gives it the sheep's body: its attack and speed. Its faction is its true
  type's (§2 C), so a sheeped kobold is still a kobold's enemy of yours.
- The sheep is a new beast type (creatures/sheep.toml, wildlife, a 1d2 butt).

## 7. Perception, monsters, saves

- **Display.** The player's `SeenActor.creature` (perception/seen.rs:41) is the body type, so
  `glyphs.rs:73` draws the bear's `q` or the sheep's glyph. The change plays the existing glyph
  morph (ui/morph_demo.rs). The message line still says "you" (phrase.rs:24).
- **Monsters** react by faction, which never changes. Kin of the body's group ignore you until you
  attack one (`beast_friend::calms`, allies/beast_friend.rs:31).
- **Stairs:** `stairs` is in no body's blocks, and the loader refuses it in a form's `blocks`.
  Every character can take the stairs.
- **Saves.** Pinned, no shims. `underneath` and `Character::species` are `#[serde(default)]`,
  skipped while `None`. Saves change.

**A beast body may do** (rules/polymorph.toml):

| Action (actions.toml) | Beast body | A temporary form also blocks |
|---|---|---|
| step, wait, hold_back, **stairs**, melee, kick, search, pray, eat, climb, dig, forage, intimidate, open_door, close_door, pick_up, drop, drink | allowed | `pick_up`, `drop`, `drink` |
| chat, cast, read, study, scribe, decipher, wield, wear, body_armor, ready, reload, shoot, throw, light, hood, open_chest, unlock, pick_lock, craft, temper, whittle, salvage, gather, disarm, heal, song, steal, tame, throw_voice, call_familiar | blocked | — |

## 8. The owner's answers (2026-12-05)

| Question | Answer |
|---|---|
| Gear | temporary: everything melds and gives nothing, no pack; permanent: unfitting items drop, then the heaviest over the carry limit |
| Death in a shape | death |
| Undoing a permanent change | never: a build opportunity |
| Kinship | yes |
| Scores | derived racial tables for every species replace the old race's (§1) |
| First template | half-elf = human + template |
| Bear shape | the druid's level-1 spell, the bear's derived table; balance later |
| Hostile polymorph | one *Sheep* spell; balance later |
| Stairs | every body |

## 9. Slices (test-first, one behaviour per test)

| # | Slice | Needs | Red tests (`ascmearc-core`) | Docs, wiki, lang (en + fi) |
|---|---|---|---|---|
| 1 | **Species tables**: `Content::species`, the derivation, `[derive]`, kin talents, race `tags`, a generated wiki table | — | `species_of_a_type_derives_stats_from_average`, `species_of_a_type_with_race_is_that_race`, `species_hp_is_base_hp_percent`, `species_of_a_beast_holds_its_kin_talent` | docs/dev/content.md; spec/12-character.md "Species"; xtask/src/wiki species table; kin talent lines |
| 2 | **Form core**: `form`, `underneath`, `reshape`, class C changes, form scores, HP, beast blocks, stairs never blocked | 1 | `hostile_kobold_still_attacks_bear_shaped_player`, `shaped_player_keeps_alignment_side`, `form_adds_its_table_to_base_scores`, `level_up_in_form_adds_own_toughness`, `form_keeps_hp_fraction`, `later_form_wins_until_it_ends`, `beast_body_refuses_reading`, `loader_refuses_stairs_in_form_blocks`, `look_at_self_in_form_says_you` | docs/dev/status-effects.md; wiki/src/polymorph.md; refusal lines |
| 3 | **Meld**: stash and return, `[temporary] blocks`, effect `needs`, cache key | 2 | `form_strikes_with_claws_not_sword`, `melded_armour_gives_nothing`, `form_refuses_pick_up`, `third_hand_dormant_in_form`, **`third_hand_and_its_weapon_back_after_bear_shape`**, `gift_given_in_form_sheds_nothing`, `venom_toothed_bite_poisons_in_form`, `death_in_form_ends_the_run` | docs/dev/equipment.md, profane-gifts.md; wiki profane-gifts; Equipment snapshot |
| 4 | **Bear shape**: talent, spell, status, *Resume your shape*, druid level 1 | 3 | `druid_knows_bear_shape_at_level_one`, `bear_shape_gives_the_bear_body`, `resume_shape_ends_bear_shape` | spec/11-magic.md, docs/dev/spells.md; class, spell, status, ability lines; abilities-menu snapshot |
| 5 | **Permanent change**: `change_species`, `Character::species`, the drops, potion and trap, the record | 1, 2 | **`three_armed_dwarf_turned_goblin_keeps_third_hand`**, `race_change_replaces_the_table`, `race_change_regrants_racial_talents`, `species_change_drops_what_has_no_slot`, `species_change_drops_heaviest_over_limit`, `rat_keeps_level_and_skills`, `fallen_rat_is_named_by_type` | docs/dev/character-creation.md, burden.md; wiki races.md, polymorph.md; potion, trap, drop lines |
| 6 | **Templates and half-elf**: tree, loader, generic `bestow`, the lineage, half-elf moved | 1 | `template_refused_without_needs`, `template_on_a_kobold`, `half_elf_is_a_human_with_the_template`, `half_elf_template_survives_a_change_of_race`, `diplomat_needs_half_elf_lineage` | docs/dev/profane-gifts.md becomes the layers topic, character-creation.md; wiki races.md; lineage and template lines |
| 7 | **Sheep**: creature, spell, status, a caster | 3 | `sheep_turns_the_player_into_a_sheep_for_a_while`, `sheeped_kobold_keeps_its_faction` | docs/dev/spells.md; wiki spells and creatures tables; sheep lines |

Order: 1; then 2 and 6 in parallel; then 3 and 5; then 4 and 7. Each runs `replay --create` and
`--verify` on a polymorph run. No golden: the glyph is a `--capture` on the PR, and the morph is a
clip.
